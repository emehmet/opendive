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
  const rafRef = useRef<number | null>(null);
  const maxTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const speechDetectedRef = useRef(false);
  const manualStopRef = useRef(false);
  const idleCancelledRef = useRef(false);

  const callbackRef = useRef(onTranscriptReady);
  callbackRef.current = onTranscriptReady;
  const beforeStartRef = useRef(onBeforeStart);
  beforeStartRef.current = onBeforeStart;
  const hasCloudKeyRef = useRef(hasCloudVoiceKey);
  hasCloudKeyRef.current = hasCloudVoiceKey;

  const stopMetering = useCallback(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    if (maxTimerRef.current) {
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
    manualStopRef.current = true;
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
        manualStopRef.current = false;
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

        // Start Web Audio analyser for real-time sound waves & silence VAD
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
          let lastFrameAt = startedAt;
          let lastUiEmitAt = startedAt;
          let lastLoudAt = startedAt;
          let speechAccumMs = 0;

          const tick = (now: number) => {
            if (!recorderRef.current || recorderRef.current.state !== "recording") {
              return;
            }
            const dt = now - lastFrameAt;
            lastFrameAt = now;

            analyser.getByteFrequencyData(freqBins);
            analyser.getByteTimeDomainData(timeBins);

            let sqSum = 0;
            for (let i = 0; i < timeBins.length; i++) {
              const norm = (timeBins[i] - 128) / 128;
              sqSum += norm * norm;
            }
            const rms = Math.sqrt(sqSum / timeBins.length);

            // Track voice activity & auto-stop after 1200ms silence once speech began
            if (rms > 0.022) {
              speechAccumMs += dt;
              lastLoudAt = now;
              if (speechAccumMs >= 120) {
                speechDetectedRef.current = true;
              }
            }

            if (speechDetectedRef.current && now - lastLoudAt >= 1200) {
              recorderRef.current.stop();
              return;
            }
            if (!speechDetectedRef.current && now - startedAt >= 7000) {
              idleCancelledRef.current = true;
              recorderRef.current.stop();
              return;
            }

            if (now - lastUiEmitAt >= 42) {
              lastUiEmitAt = now;
              const level = Math.min(1, rms * 5.2);
              const avgRange = (start: number, end: number) => {
                let s = 0;
                for (let idx = start; idx <= end; idx++) {
                  s += freqBins[idx] ?? 0;
                }
                return Math.min(1, s / ((end - start + 1) * 190));
              };
              setAudioLevel(level);
              setBands([
                avgRange(2, 5),
                avgRange(6, 11),
                avgRange(12, 20),
                avgRange(21, 34),
              ]);
            }

            rafRef.current = requestAnimationFrame(tick);
          };

          rafRef.current = requestAnimationFrame(tick);
        }

        maxTimerRef.current = setTimeout(() => {
          if (recorderRef.current && recorderRef.current.state === "recording") {
            recorderRef.current.stop();
          }
        }, 20000);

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
    rec.continuous = false;
    rec.interimResults = true;

    let finalAccum = "";
    let fellBack = false;

    rec.onresult = (ev) => {
      let interim = "";
      for (let i = ev.resultIndex; i < ev.results.length; i++) {
        const res = ev.results[i];
        const txt = res[0]?.transcript ?? "";
        if (res.isFinal) {
          finalAccum += `${txt} `;
        } else {
          interim += txt;
        }
      }
      setInterimText((finalAccum + interim).trim());
    };

    rec.onerror = (ev) => {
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
      if (fellBack) return;
      setListening(false);
      const finished = finalAccum.trim();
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

    // Explicit Web Speech mode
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
