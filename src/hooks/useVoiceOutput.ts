import { useCallback, useEffect, useRef, useState } from "react";
import { invokeCmd, isTauriRuntime } from "./useTauriEvents";
import type { SynthesizedSpeech } from "../types";

export function useVoiceOutput(_language?: string) {
  const [speaking, setSpeaking] = useState(false);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const blobUrlRef = useRef<string | null>(null);
  const safetyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const playSeqRef = useRef<number>(0);

  const cleanupAudio = useCallback(() => {
    if (safetyTimerRef.current) {
      clearTimeout(safetyTimerRef.current);
      safetyTimerRef.current = null;
    }
    if (audioRef.current) {
      try {
        audioRef.current.onended = null;
        audioRef.current.onerror = null;
        audioRef.current.pause();
        audioRef.current.src = "";
      } catch {
        // ignore
      }
      audioRef.current = null;
    }
    if (blobUrlRef.current) {
      URL.revokeObjectURL(blobUrlRef.current);
      blobUrlRef.current = null;
    }
  }, []);

  useEffect(() => {
    return () => {
      playSeqRef.current += 1;
      cleanupAudio();
    };
  }, [cleanupAudio]);

  const stopSpeaking = useCallback(() => {
    playSeqRef.current += 1;
    cleanupAudio();
    setSpeaking(false);
  }, [cleanupAudio]);

  const speak = useCallback(
    async (rawText: string) => {
      const text = rawText.trim();
      if (!text || !isTauriRuntime()) return;

      const seq = ++playSeqRef.current;
      cleanupAudio();
      setSpeaking(false);

      const res = await invokeCmd<SynthesizedSpeech | null>(
        "synthesize_speech",
        { text }
      ).catch(() => null);

      if (seq !== playSeqRef.current || !res?.audio_base64) {
        setSpeaking(false);
        return;
      }

      try {
        const binary = atob(res.audio_base64);
        const bytes = new Uint8Array(binary.length);
        for (let i = 0; i < binary.length; i++) {
          bytes[i] = binary.charCodeAt(i);
        }
        const blob = new Blob([bytes], {
          type: res.mime_type || "audio/wav",
        });
        const url = URL.createObjectURL(blob);
        if (seq !== playSeqRef.current) {
          URL.revokeObjectURL(url);
          return;
        }

        const audio = new Audio(url);
        blobUrlRef.current = url;
        audioRef.current = audio;

        const finish = () => {
          if (audioRef.current === audio) {
            cleanupAudio();
            setSpeaking(false);
          }
        };

        audio.onended = finish;
        audio.onerror = finish;
        safetyTimerRef.current = setTimeout(
          finish,
          Math.max(12000, Math.min(60000, text.length * 140))
        );

        setSpeaking(true);
        await audio.play();
      } catch {
        cleanupAudio();
        setSpeaking(false);
      }
    },
    [cleanupAudio]
  );

  return { speaking, speak, stopSpeaking };
}
