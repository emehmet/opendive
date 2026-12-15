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
  onTranscriptReady: (text: string) => void;
}

export function useVoiceInput({
  voiceEngine,
  language,
  onTranscriptReady,
}: UseVoiceInputOptions) {
  const [listening, setListening] = useState(false);
  const [transcribing, setTranscribing] = useState(false);
  const [interimText, setInterimText] = useState("");
  const [voiceError, setVoiceError] = useState<string | null>(null);

  const recognitionRef = useRef<SpeechRecognitionInstance | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const callbackRef = useRef(onTranscriptReady);
  callbackRef.current = onTranscriptReady;

  const cleanupMedia = useCallback(() => {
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
  }, []);

  useEffect(() => cleanupMedia, [cleanupMedia]);

  const startWebSpeech = useCallback((): boolean => {
    const Ctor = getSpeechRecognitionCtor();
    if (!Ctor) return false;

    const rec = new Ctor();
    rec.lang = language === "en" ? "en-US" : "tr-TR";
    rec.continuous = false;
    rec.interimResults = true;

    let finalAccum = "";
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
      setVoiceError(ev.error || "speech_error");
      setListening(false);
      setInterimText("");
    };

    rec.onend = () => {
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
    rec.start();
    return true;
  }, [language]);

  const startMediaRecorder = useCallback(
    async (engine: "whisper" | "gemini") => {
      try {
        setVoiceError(null);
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
          const blob = new Blob(chunksRef.current, { type: mimeType });
          chunksRef.current = [];
          stream.getTracks().forEach((t) => t.stop());
          streamRef.current = null;
          recorderRef.current = null;

          if (blob.size < 200) return;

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

        setListening(true);
        rec.start();
      } catch (err) {
        setListening(false);
        setVoiceError(
          err instanceof Error ? err.message : "Microphone unavailable"
        );
      }
    },
    []
  );

  const toggleVoice = useCallback(() => {
    if (listening) {
      if (recognitionRef.current) {
        recognitionRef.current.stop();
      } else if (recorderRef.current && recorderRef.current.state !== "inactive") {
        recorderRef.current.stop();
      }
      return;
    }

    if (voiceEngine === "webspeech") {
      const ok = startWebSpeech();
      if (!ok) {
        // Fallback gracefully to Whisper / Gemini audio if WebView lacks SpeechRecognition
        void startMediaRecorder("gemini");
      }
    } else {
      void startMediaRecorder(voiceEngine);
    }
  }, [listening, voiceEngine, startMediaRecorder, startWebSpeech]);

  return {
    listening,
    transcribing,
    interimText,
    voiceError,
    toggleVoice,
  };
}
