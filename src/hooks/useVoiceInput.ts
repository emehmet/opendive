import { useCallback, useEffect, useRef, useState } from "react";
import { invokeCmd } from "./useTauriEvents";
import type { VoiceEngine } from "../types";

interface SpeechRecognitionAlt {
  transcript: string;
}

interface SpeechRecognitionRes {
  isFinal: boolean;
  0: SpeechRecognitionAlt;
}

interface SpeechRecognitionEvt {
  resultIndex: number;
  results: {
    length: number;
    [index: number]: SpeechRecognitionRes;
  };
}

interface SpeechRecognitionErrorEvt {
  error: string;
}

interface SpeechRecognitionInstance {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  onresult: ((ev: SpeechRecognitionEvt) => void) | null;
  onerror: ((ev: SpeechRecognitionErrorEvt) => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
}

type SpeechCtor = new () => SpeechRecognitionInstance;

function getSpeechRecognitionCtor(): SpeechCtor | null {
  const win = window as unknown as {
    SpeechRecognition?: SpeechCtor;
    webkitSpeechRecognition?: SpeechCtor;
  };
  return win.SpeechRecognition ?? win.webkitSpeechRecognition ?? null;
}

function getAudioContextCtor(): typeof AudioContext | null {
  const win = window as unknown as {
    AudioContext?: typeof AudioContext;
    webkitAudioContext?: typeof AudioContext;
  };
  return win.AudioContext ?? win.webkitAudioContext ?? null;
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onloadend = () => {
      const result = reader.result;
      if (typeof result === "string") {
        const comma = result.indexOf(",");
        resolve(comma >= 0 ? result.slice(comma + 1) : result);
      } else {
        reject(new Error("Unexpected FileReader result"));
      }
    };
    reader.onerror = () => reject(new Error("Failed to read audio blob"));
    reader.readAsDataURL(blob);
  });
}

export interface UseVoiceInputOptions {
  voiceEngine: VoiceEngine;
  language: string;
  hasCloudVoiceKey: boolean;
  onTranscriptReady: (text: string) => void;
  onBeforeStart?: () => void;
}

export function useVoiceInput({
  voiceEngine,
  language,
  hasCloudVoiceKey,
  onTranscriptReady,
  onBeforeStart,
}: UseVoiceInputOptions) {
  const [listening, setListening] = useState(false);
  const [transcribing, setTranscribing] = useState(false);
  const [interimText, setInterimText] = useState("");
  const [voiceError, setVoiceError] = useState<string | null>(null);
  const [audioLevel, setAudioLevel] = useState(0);
  const [bands, setBands] = useState<[number, number, number, number]>([
    0, 0, 0, 0,
  ]);

  const recognitionRef = useRef<SpeechRecognitionInstance | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const vadIntervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const wsSilenceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const maxTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const speechDetectedRef = useRef(false);
  const idleCancelledRef = useRef(false);

  const callbackRef = useRef(onTranscriptReady);
  callbackRef.current = onTranscriptReady;
  const beforeStartRef = useRef(onBeforeStart);
  beforeStartRef.current = onBeforeStart;
  const hasCloudKeyRef = useRef(hasCloudVoiceKey);
  hasCloudKeyRef.current = hasCloudVoiceKey;

  const stopMetering = useCallback(() => {
    if (vadIntervalRef.current !== null) {
      clearInterval(vadIntervalRef.current);
      vadIntervalRef.current = null;
    }
    if (wsSilenceTimerRef.current !== null) {
      clearTimeout(wsSilenceTimerRef.current);
      wsSilenceTimerRef.current = null;
    }
    if (maxTimerRef.current !== null) {
      clearTimeout(maxTimerRef.current);
      maxTimerRef.current = null;
    }
    if (audioCtxRef.current) {
      audioCtxRef.current.close().catch(() => {});
      audioCtxRef.current = null;
    }
    setAudioLevel(0);
    setBands([0, 0, 0, 0]);
  }, []);

  const cleanupMedia = useCallback(() => {
    stopMetering();
    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // ignore
      }
      recognitionRef.current = null;
    }
    if (recorderRef.current && recorderRef.current.state !== "inactive") {
      try {
        recorderRef.current.stop();
      } catch {
        // ignore
      }
    }
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
    }
  }, [stopMetering]);

  useEffect(() => cleanupMedia, [cleanupMedia]);

  const stopListening = useCallback(() => {
    if (wsSilenceTimerRef.current !== null) {
      clearTimeout(wsSilenceTimerRef.current);
      wsSilenceTimerRef.current = null;
    }
    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // ignore
      }
    } else if (recorderRef.current && recorderRef.current.state !== "inactive") {
      try {
        recorderRef.current.stop();
      } catch {
        // ignore
      }
    }
  }, []);

  const startMediaRecorder = useCallback(
    async (engine: "auto" | "whisper" | "gemini") => {
      try {
        beforeStartRef.current?.();
        setVoiceError(null);
        speechDetectedRef.current = false;
        idleCancelledRef.current = false;

        const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
        streamRef.current = stream;
        chunksRef.current = [];

        const mimeType = MediaRecorder.isTypeSupported("audio/webm;codecs=opus")
          ? "audio/webm;codecs=opus"
          : MediaRecorder.isTypeSupported("audio/webm")
            ? "audio/webm"
            : "audio/mp4";

        const rec = new MediaRecorder(stream, { mimeType });
        recorderRef.current = rec;

        rec.ondataavailable = (ev) => {
          if (ev.data.size > 0) {
            chunksRef.current.push(ev.data);
          }
        };

        rec.onstop = async () => {
          setListening(false);
          stopMetering();
          const blob = new Blob(chunksRef.current, { type: mimeType });
          chunksRef.current = [];
          stream.getTracks().forEach((t) => t.stop());
          streamRef.current = null;
          recorderRef.current = null;

          const skipSilentIdle =
            idleCancelledRef.current && !speechDetectedRef.current;
          if (skipSilentIdle || blob.size < 350) {
            return;
          }

          setTranscribing(true);
          try {
            const audioBase64 = await blobToBase64(blob);
            const transcript = await invokeCmd<string>("transcribe_audio", {
              audioBase64,
              mimeType: mimeType.split(";")[0],
              engine,
            });
            if (transcript.trim()) {
              callbackRef.current(transcript.trim());
            }
          } catch (err) {
            setVoiceError(
              err instanceof Error ? err.message : String(err)
            );
          } finally {
            setTranscribing(false);
          }
        };

        // Adaptive noise-floor + hysteresis VAD on fixed 45ms timer (never throttled when blurred)
        const AudioCtx = getAudioContextCtor();
        if (AudioCtx) {
          const ctx = new AudioCtx();
          audioCtxRef.current = ctx;
          const analyser = ctx.createAnalyser();
          analyser.fftSize = 256;
          analyser.smoothingTimeConstant = 0.65;
          const source = ctx.createMediaStreamSource(stream);
          source.connect(analyser);

          const freqBins = new Uint8Array(analyser.frequencyBinCount);
          const timeBins = new Uint8Array(analyser.fftSize);

          const startedAt = performance.now();
          let lastTickAt = startedAt;
          let lastLoudAt = startedAt;
          let speechAccumMs = 0;
          let noiseFloor = 0.005;
          let calibSamples = 0;

          vadIntervalRef.current = setInterval(() => {
            if (!recorderRef.current || recorderRef.current.state !== "recording") {
              return;
            }
            const now = performance.now();
            const dt = Math.max(10, now - lastTickAt);
            lastTickAt = now;

            analyser.getByteFrequencyData(freqBins);
            analyser.getByteTimeDomainData(timeBins);

            let sqSum = 0;
            for (let i = 0; i < timeBins.length; i++) {
              const norm = (timeBins[i] - 128) / 128;
              sqSum += norm * norm;
            }
            const rms = Math.sqrt(sqSum / timeBins.length);

            if (!speechDetectedRef.current) {
              if (calibSamples < 5 || rms < 0.035) {
                noiseFloor = Math.min(
                  0.018,
                  Math.max(0.002, noiseFloor * 0.92 + rms * 0.08)
                );
                calibSamples += 1;
              }
            }

            const startThreshold = Math.max(0.014, noiseFloor * 2.4);
            const continueThreshold = Math.max(0.009, noiseFloor * 1.6);

            if (!speechDetectedRef.current) {
              if (rms >= startThreshold) {
                speechAccumMs += dt;
                lastLoudAt = now;
                if (speechAccumMs >= 160) {
                  speechDetectedRef.current = true;
                }
              } else if (now - startedAt >= 12000) {
                idleCancelledRef.current = true;
                recorderRef.current.stop();
                return;
              }
            } else {
              if (rms >= continueThreshold) {
                lastLoudAt = now;
              }
              // Allow 2.6s of natural breathing/thinking pause while speaking
              if (now - lastLoudAt >= 2600) {
                recorderRef.current.stop();
                return;
              }
            }

            const level = Math.min(1, rms * 8.0);
            const avgRange = (start: number, end: number) => {
              let s = 0;
              for (let idx = start; idx <= end; idx++) {
                s += freqBins[idx] ?? 0;
              }
              return Math.min(1, s / ((end - start + 1) * 165));
            };
            setAudioLevel(level);
            setBands([
              avgRange(2, 5),
              avgRange(6, 11),
              avgRange(12, 20),
              avgRange(21, 34),
            ]);
          }, 45);
        }

        maxTimerRef.current = setTimeout(() => {
          if (recorderRef.current && recorderRef.current.state === "recording") {
            recorderRef.current.stop();
          }
        }, 60000);

        setListening(true);
        rec.start(250);
      } catch (err) {
        stopMetering();
        setListening(false);
        setVoiceError(
          err instanceof Error ? err.message : "Mikrofon kullanılamıyor"
        );
      }
    },
    [stopMetering]
  );

  const startWebSpeech = useCallback((): boolean => {
    const Ctor = getSpeechRecognitionCtor();
    if (!Ctor) return false;

    beforeStartRef.current?.();
    const rec = new Ctor();
    rec.lang = language === "en" ? "en-US" : "tr-TR";
    rec.continuous = true;
    rec.interimResults = true;

    let latestTranscript = "";
    let fellBack = false;

    const clearWsTimer = () => {
      if (wsSilenceTimerRef.current !== null) {
        clearTimeout(wsSilenceTimerRef.current);
        wsSilenceTimerRef.current = null;
      }
    };

    rec.onresult = (ev) => {
      const parts: string[] = [];
      for (let i = 0; i < ev.results.length; i++) {
        const txt = ev.results[i][0]?.transcript?.trim() ?? "";
        if (txt) {
          parts.push(txt);
        }
      }
      const combined = parts.join(" ").trim();
      latestTranscript = combined;
      setInterimText(combined);

      clearWsTimer();
      if (combined) {
        wsSilenceTimerRef.current = setTimeout(() => {
          try {
            rec.stop();
          } catch {
            // ignore
          }
        }, 2600);
      }
    };

    rec.onerror = (ev) => {
      clearWsTimer();
      const code = ev.error || "speech_error";
      setListening(false);
      setInterimText("");
      recognitionRef.current = null;
      if (
        (code === "network" || code === "service-not-allowed") &&
        hasCloudKeyRef.current
      ) {
        fellBack = true;
        void startMediaRecorder("auto");
        return;
      }
      if (code !== "aborted" && code !== "no-speech") {
        setVoiceError(code);
      }
    };

    rec.onend = () => {
      clearWsTimer();
      if (fellBack) return;
      setListening(false);
      const finished = latestTranscript.trim();
      setInterimText("");
      recognitionRef.current = null;
      if (finished) {
        callbackRef.current(finished);
      }
    };

    recognitionRef.current = rec;
    setVoiceError(null);
    setInterimText("");
    setListening(true);
    try {
      rec.start();
    } catch {
      clearWsTimer();
      setListening(false);
      recognitionRef.current = null;
      return false;
    }
    return true;
  }, [language, startMediaRecorder]);

  const toggleVoice = useCallback(() => {
    if (listening) {
      stopListening();
      return;
    }

    if (voiceEngine === "whisper" || voiceEngine === "gemini") {
      void startMediaRecorder(voiceEngine);
      return;
    }

    if (voiceEngine === "auto") {
      if (hasCloudKeyRef.current) {
        void startMediaRecorder("auto");
      } else if (!startWebSpeech()) {
        void startMediaRecorder("auto");
      }
      return;
    }

    const ok = startWebSpeech();
    if (!ok) {
      void startMediaRecorder("auto");
    }
  }, [listening, voiceEngine, stopListening, startMediaRecorder, startWebSpeech]);

  return {
    listening,
    transcribing,
    interimText,
    voiceError,
    audioLevel,
    bands,
    toggleVoice,
    stopListening,
  };
}
