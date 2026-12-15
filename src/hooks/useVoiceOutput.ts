import { useCallback, useEffect, useRef, useState } from "react";

function pickPreferredVoice(
  voices: SpeechSynthesisVoice[],
  language: string
): SpeechSynthesisVoice | null {
  if (voices.length === 0) return null;
  const targetPrefix = language === "en" ? "en" : "tr";
  const matching = voices.filter((v) =>
    v.lang.toLowerCase().startsWith(targetPrefix)
  );
  if (matching.length === 0) return null;

  const preferredHints =
    targetPrefix === "tr"
      ? ["emel", "tolga", "yelda", "natural", "google", "online"]
      : ["natural", "aria", "jenny", "samantha", "google", "online"];

  for (const hint of preferredHints) {
    const found = matching.find((v) => v.name.toLowerCase().includes(hint));
    if (found) return found;
  }
  return matching[0];
}

export function useVoiceOutput(language: string) {
  const [speaking, setSpeaking] = useState(false);
  const voicesRef = useRef<SpeechSynthesisVoice[]>([]);
  const safetyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (typeof window === "undefined" || !("speechSynthesis" in window)) {
      return;
    }
    const synth = window.speechSynthesis;
    const refresh = () => {
      voicesRef.current = synth.getVoices();
    };
    refresh();
    synth.addEventListener("voiceschanged", refresh);
    return () => {
      synth.removeEventListener("voiceschanged", refresh);
      if (safetyTimerRef.current) clearTimeout(safetyTimerRef.current);
      try {
        synth.cancel();
      } catch {
        // ignore
      }
    };
  }, []);

  const stopSpeaking = useCallback(() => {
    if (safetyTimerRef.current) {
      clearTimeout(safetyTimerRef.current);
      safetyTimerRef.current = null;
    }
    if (typeof window !== "undefined" && "speechSynthesis" in window) {
      try {
        window.speechSynthesis.cancel();
      } catch {
        // ignore
      }
    }
    setSpeaking(false);
  }, []);

  const speak = useCallback(
    (rawText: string) => {
      const text = rawText.trim();
      if (!text) return;
      if (typeof window === "undefined" || !("speechSynthesis" in window)) {
        return;
      }

      stopSpeaking();
      try {
        const synth = window.speechSynthesis;
        const utter = new SpeechSynthesisUtterance(text);
        utter.lang = language === "en" ? "en-US" : "tr-TR";
        utter.rate = 1.04;
        const voices =
          voicesRef.current.length > 0 ? voicesRef.current : synth.getVoices();
        const selected = pickPreferredVoice(voices, language);
        if (selected) {
          utter.voice = selected;
        }
        utter.onstart = () => setSpeaking(true);
        utter.onend = () => {
          if (safetyTimerRef.current) {
            clearTimeout(safetyTimerRef.current);
            safetyTimerRef.current = null;
          }
          setSpeaking(false);
        };
        utter.onerror = () => {
          if (safetyTimerRef.current) {
            clearTimeout(safetyTimerRef.current);
            safetyTimerRef.current = null;
          }
          setSpeaking(false);
        };

        setSpeaking(true);
        safetyTimerRef.current = setTimeout(() => setSpeaking(false), 18000);
        synth.speak(utter);
      } catch {
        setSpeaking(false);
      }
    },
    [language, stopSpeaking]
  );

  return { speaking, speak, stopSpeaking };
}
