import { useCallback, useEffect, useRef, useState } from "react";
import { invokeCmd } from "./useTauriEvents";
import { getCopy } from "../i18n";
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

const AUDIO_CONSTRAINTS: MediaTrackConstraints = {
  echoCancellation: true,
  noiseSuppression: true,
  autoGainControl: true,
};

export interface UseVoiceInputOptions {
  voiceEngine: VoiceEngine;
  language: string;
  hasCloudVoiceKey: boolean;
  bargeInEnabled?: boolean;
  bargeInBlocked?: boolean;
  onTranscriptReady: (text: string) => void;
  onBeforeStart?: () => void;
}

export function useVoiceInput({
  voiceEngine,
  language,
  hasCloudVoiceKey,
  bargeInEnabled = false,
  bargeInBlocked = false,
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

  const generation = useRef(0);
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

  // Hands-Free Barge-In passive monitor refs
  const bargeIntervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const bargeCtxRef = useRef<AudioContext | null>(null);
  const bargeStreamRef = useRef<MediaStream | null>(null);

  const callbackRef = useRef(onTranscriptReady);
  callbackRef.current = onTranscriptReady;
  const beforeStartRef = useRef(onBeforeStart);
  beforeStartRef.current = onBeforeStart;
  const hasCloudKeyRef = useRef(hasCloudVoiceKey);
  hasCloudKeyRef.current = hasCloudVoiceKey;

  const stopBargeInMonitor = useCallback(() => {
    if (bargeIntervalRef.current !== null) {
      clearInterval(bargeIntervalRef.current);
      bargeIntervalRef.current = null;
    }
    if (bargeCtxRef.current) {
      bargeCtxRef.current.close().catch(() => {});
      bargeCtxRef.current = null;
    }
    if (bargeStreamRef.current) {
      bargeStreamRef.current.getTracks().forEach((t) => t.stop());
      bargeStreamRef.current = null;
    }
  }, []);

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
    generation.current++;
    stopBargeInMonitor();
    stopMetering();
    setListening(false);
    setTranscribing(false);
    setInterimText("");
    chunksRef.current = [];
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
  }, [stopBargeInMonitor, stopMetering]);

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
    } else if (
      recorderRef.current &&
      recorderRef.current.state !== "inactive"
    ) {
      try {
        recorderRef.current.stop();
      } catch {
        // ignore
      }
    }
  }, []);

  const beginRecordingFromStream = useCallback(
    (
      stream: MediaStream,
      engine: "auto" | "whisper" | "gemini",
      preDetectedSpeech: boolean
    ) => {
      try {
        const id = ++generation.current;
        streamRef.current = stream;
        chunksRef.current = [];
        speechDetectedRef.current = preDetectedSpeech;
        idleCancelledRef.current = false;

        const mimeType = MediaRecorder.isTypeSupported("audio/webm;codecs=opus")
          ? "audio/webm;codecs=opus"
          : MediaRecorder.isTypeSupported("audio/webm")
            ? "audio/webm"
            : "audio/mp4";

        let rec: MediaRecorder;
        try {
          rec = new MediaRecorder(stream, {
            mimeType,
            audioBitsPerSecond: 24000,
          });
        } catch {
          rec = new MediaRecorder(stream, { mimeType });
        }
        recorderRef.current = rec;

        rec.ondataavailable = (ev) => {
          if (id === generation.current && ev.data.size > 0) {
            chunksRef.current.push(ev.data);
          }
        };

        rec.onstop = async () => {
          if (id !== generation.current) return;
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
            if (id !== generation.current) return;
            const transcript = await invokeCmd<string>("transcribe_audio", {
              audioBase64,
              mimeType: mimeType.split(";")[0],
              engine,
            });
            if (id === generation.current && transcript.trim()) {
              callbackRef.current(transcript.trim());
            }
          } catch (err) {
            if (id !== generation.current) return;
            setVoiceError(err instanceof Error ? err.message : String(err));
          } finally {
            if (id === generation.current) setTranscribing(false);
          }
        };

        // Adaptive noise-floor + hysteresis VAD on fixed 40ms timer (never throttled when blurred)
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
          let totalSpeechMs = preDetectedSpeech ? 350 : 0;
          let noiseFloor = 0.005;
          let calibSamples = 0;
          let smoothLevel = 0;
          let smoothBands: [number, number, number, number] = [0, 0, 0, 0];

          vadIntervalRef.current = setInterval(() => {
            if (
              !recorderRef.current ||
              recorderRef.current.state !== "recording"
            ) {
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
                  totalSpeechMs += speechAccumMs;
                }
              } else if (now - startedAt >= 12000) {
                idleCancelledRef.current = true;
                recorderRef.current.stop();
                return;
              }
            } else {
              if (rms >= continueThreshold) {
                lastLoudAt = now;
                totalSpeechMs += dt;
              }
              const silenceLimit = preDetectedSpeech
                ? totalSpeechMs >= 650
                  ? 1150
                  : 1750
                : totalSpeechMs >= 800
                  ? 1400
                  : 2150;
              if (now - lastLoudAt >= silenceLimit) {
                recorderRef.current.stop();
                return;
              }
            }

            const rawLevel = Math.min(1, rms * 8.2);
            const avgRange = (start: number, end: number) => {
              let s = 0;
              for (let idx = start; idx <= end; idx++) {
                s += freqBins[idx] ?? 0;
              }
              return Math.min(1, s / ((end - start + 1) * 160));
            };
            const b0 = avgRange(2, 5);
            const b1 = avgRange(6, 11);
            const b2 = avgRange(12, 20);
            const b3 = avgRange(21, 34);

            smoothLevel = smoothLevel * 0.42 + rawLevel * 0.58;
            smoothBands = [
              smoothBands[0] * 0.42 + b0 * 0.58,
              smoothBands[1] * 0.42 + b1 * 0.58,
              smoothBands[2] * 0.42 + b2 * 0.58,
              smoothBands[3] * 0.42 + b3 * 0.58,
            ];
            setAudioLevel(smoothLevel);
            setBands(smoothBands);
          }, 40);
        }

        maxTimerRef.current = setTimeout(() => {
          if (
            recorderRef.current &&
            recorderRef.current.state === "recording"
          ) {
            recorderRef.current.stop();
          }
        }, 60000);

        setListening(true);
        rec.start(250);
      } catch (err) {
        stopMetering();
        stream.getTracks().forEach((t) => t.stop());
        streamRef.current = null;
        setListening(false);
        setVoiceError(
          err instanceof Error ? err.message : "Mikrofon kullanılamıyor"
        );
      }
    },
    [stopMetering]
  );

  const startMediaRecorder = useCallback(
    async (engine: "auto" | "whisper" | "gemini") => {
      try {
        const id = ++generation.current;
        stopBargeInMonitor();
        beforeStartRef.current?.();
        setVoiceError(null);
        const stream = await navigator.mediaDevices.getUserMedia({
          audio: AUDIO_CONSTRAINTS,
        });
        if (id !== generation.current) {
          stream.getTracks().forEach((t) => t.stop());
          return;
        }
        beginRecordingFromStream(stream, engine, false);
      } catch (err) {
        stopMetering();
        setListening(false);
        setVoiceError(
          err instanceof Error ? err.message : "Mikrofon kullanılamıyor"
        );
      }
    },
    [beginRecordingFromStream, stopBargeInMonitor, stopMetering]
  );

  // Hands-free passive VAD monitor while agent is actively working
  useEffect(() => {
    const canMonitor =
      bargeInEnabled &&
      !bargeInBlocked &&
      hasCloudVoiceKey &&
      !listening &&
      !transcribing;

    if (!canMonitor) {
      stopBargeInMonitor();
      return;
    }

    const watchId = generation.current;
    let cancelled = false;
    const armTimer = setTimeout(async () => {
      try {
        const AudioCtx = getAudioContextCtor();
        if (!AudioCtx || !navigator.mediaDevices?.getUserMedia || cancelled) {
          return;
        }
        const stream = await navigator.mediaDevices.getUserMedia({
          audio: AUDIO_CONSTRAINTS,
        });
        if (cancelled || watchId !== generation.current) {
          stream.getTracks().forEach((t) => t.stop());
          return;
        }
        bargeStreamRef.current = stream;

        const ctx = new AudioCtx();
        bargeCtxRef.current = ctx;
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 256;
        analyser.smoothingTimeConstant = 0.65;
        const source = ctx.createMediaStreamSource(stream);
        source.connect(analyser);

        const timeBins = new Uint8Array(analyser.fftSize);
        let noiseFloor = 0.008;
        let calibSamples = 0;
        let hotMs = 0;
        let lastTickAt = performance.now();

        bargeIntervalRef.current = setInterval(() => {
          if (cancelled || watchId !== generation.current) return;
          const now = performance.now();
          const dt = Math.max(10, now - lastTickAt);
          lastTickAt = now;

          analyser.getByteTimeDomainData(timeBins);
          let sqSum = 0;
          for (let i = 0; i < timeBins.length; i++) {
            const norm = (timeBins[i] - 128) / 128;
            sqSum += norm * norm;
          }
          const rms = Math.sqrt(sqSum / timeBins.length);

          if (calibSamples < 8 || rms < 0.04) {
            noiseFloor = Math.min(
              0.02,
              Math.max(0.003, noiseFloor * 0.9 + rms * 0.1)
            );
            calibSamples += 1;
          }

          const triggerThreshold = Math.max(0.024, noiseFloor * 3.0);
          if (rms >= triggerThreshold) {
            hotMs += dt;
            if (hotMs >= 220) {
              // Hand off warm microphone stream straight into full speech recording
              if (bargeIntervalRef.current !== null) {
                clearInterval(bargeIntervalRef.current);
                bargeIntervalRef.current = null;
              }
              if (bargeCtxRef.current) {
                bargeCtxRef.current.close().catch(() => {});
                bargeCtxRef.current = null;
              }
              bargeStreamRef.current = null;
              beforeStartRef.current?.();
              setVoiceError(null);
              beginRecordingFromStream(stream, "auto", true);
            }
          } else {
            hotMs = Math.max(0, hotMs - dt * 1.5);
          }
        }, 60);
      } catch {
        // Ignore silent mic unavailability in background barge-in mode
      }
    }, 350);

    return () => {
      cancelled = true;
      clearTimeout(armTimer);
      stopBargeInMonitor();
    };
  }, [
    bargeInEnabled,
    bargeInBlocked,
    hasCloudVoiceKey,
    listening,
    transcribing,
    beginRecordingFromStream,
    stopBargeInMonitor,
  ]);

  const startWebSpeech = useCallback((): boolean => {
    const Ctor = getSpeechRecognitionCtor();
    if (!Ctor) return false;

    stopBargeInMonitor();
    beforeStartRef.current?.();
    const id = ++generation.current;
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
      if (id !== generation.current) return;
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
        const wordCount = combined.split(/\s+/).filter(Boolean).length;
        const wsLimit = wordCount >= 2 ? 1500 : 2200;
        wsSilenceTimerRef.current = setTimeout(() => {
          try {
            rec.stop();
          } catch {
            // ignore
          }
        }, wsLimit);
      }
    };

    rec.onerror = (ev) => {
      if (id !== generation.current) return;
      clearWsTimer();
      const code = ev.error || "speech_error";
      setListening(false);
      setInterimText("");
      recognitionRef.current = null;
      if (code === "network" || code === "service-not-allowed") {
        if (hasCloudKeyRef.current) {
          fellBack = true;
          void startMediaRecorder("auto");
          return;
        }
        setVoiceError(getCopy(language).webSpeechNetworkError);
        return;
      }
      if (code !== "aborted" && code !== "no-speech") {
        setVoiceError(code);
      }
    };

    rec.onend = () => {
      if (id !== generation.current) return;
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
  }, [language, startMediaRecorder, stopBargeInMonitor]);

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
  }, [
    listening,
    voiceEngine,
    stopListening,
    startMediaRecorder,
    startWebSpeech,
  ]);

  return {
    listening,
    transcribing,
    interimText,
    voiceError,
    audioLevel,
    bands,
    toggleVoice,
    stopListening,
    cancelVoice: cleanupMedia,
  };
}
