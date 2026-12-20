import React, { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AlertCircle, Copy, GripHorizontal, Loader2, Send, Settings, Sparkles, X } from "lucide-react";
import ReactMarkdown from "react-markdown";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../../store/useAppStore";

interface AskSessionPayload {
    status: "ready" | "missing_key" | "error";
    imageDataUrl: string;
    logicalWidth: number;
    logicalHeight: number;
    model: string;
    message: string;
}

interface VisionChatTurn {
    role: "user" | "assistant";
    content: string;
}

const AiAskWindow: React.FC = () => {
    const { t } = useTranslation();
    const { showHUD } = useAppStore();
    const [session, setSession] = useState<AskSessionPayload | null>(null);
    const [history, setHistory] = useState<VisionChatTurn[]>([]);
    const [input, setInput] = useState("");
    const [sending, setSending] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const scrollRef = useRef<HTMLDivElement>(null);
    const inputRef = useRef<HTMLTextAreaElement>(null);

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if (e.key === "Escape") {
                getCurrentWindow().close();
            }
        };
        window.addEventListener("keydown", onKeyDown);

        const unlistenPromise = (async () => {
            const existing = await invoke<AskSessionPayload | null>("get_last_ask_session");
            if (existing) setSession(existing);
            const { listen } = await import("@tauri-apps/api/event");
            return await listen<AskSessionPayload>("ai://ask-session", (ev) => {
                setSession(ev.payload);
                setHistory([]);
                setError(null);
            });
        })();

        setTimeout(() => inputRef.current?.focus(), 80);

        return () => {
            window.removeEventListener("keydown", onKeyDown);
            unlistenPromise.then((u) => u()).catch(() => {});
        };
    }, []);

    useEffect(() => {
        if (scrollRef.current) {
            scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
        }
    }, [history, sending, error]);

    const close = () => getCurrentWindow().close();

    const startDrag = (e: React.MouseEvent) => {
        if (e.button === 0) {
            getCurrentWindow().startDragging();
        }
    };

    const openSettings = async () => {
        await invoke("open_ai_settings_window");
        await close();
    };

    const sendQuestion = async (promptText?: string) => {
        const text = (promptText ?? input).trim();
        if (!text || sending) return;

        const nextHistory: VisionChatTurn[] = [...history, { role: "user", content: text }];
        setHistory(nextHistory);
        if (!promptText) setInput("");
        setError(null);
        setSending(true);

        try {
            const reply = await invoke<string>("ai_ask_send", { history: nextHistory });
            setHistory([...nextHistory, { role: "assistant", content: reply }]);
        } catch (err) {
            setError(String(err));
        } finally {
            setSending(false);
            setTimeout(() => inputRef.current?.focus(), 40);
        }
    };

    const copyReply = async (content: string) => {
        try {
            await navigator.clipboard.writeText(content);
            showHUD(t("hud.copied"), "copy");
        } catch {
            showHUD(t("ocr_result.copy_failed"), "error");
        }
    };

    const quickPrompts = [
        t("ai_ask.preset_gear"),
        t("ai_ask.preset_translate_explain"),
        t("ai_ask.preset_advice"),
    ];

    return (
        <div className="w-full h-full float-win rounded-panel border border-line-2 flex flex-col overflow-hidden text-ink">
            {/* 顶部拖拽标题栏 */}
            <div
                onMouseDown={startDrag}
                className="h-10 px-3 border-b border-line flex items-center justify-between gap-2 shrink-0 cursor-move select-none bg-bg-1/80"
            >
                <div className="flex items-center gap-2 min-w-0">
                    <GripHorizontal className="w-3.5 h-3.5 text-muted shrink-0" />
                    <Sparkles className="w-3.5 h-3.5 text-accent shrink-0" />
                    <span className="text-[12.5px] font-bold truncate">{t("ai_ask.title")}</span>
                    {session?.model && (
                        <span className="mono text-[10px] px-1.5 py-0.5 rounded bg-accent-soft text-accent truncate">
                            {session.model}
                        </span>
                    )}
                </div>
                <button
                    type="button"
                    onMouseDown={(e) => e.stopPropagation()}
                    onClick={close}
                    className="w-7 h-7 rounded-btn flex items-center justify-center text-muted hover:text-ink hover:bg-bg-2 transition-colors"
                >
                    <X size={14} />
                </button>
            </div>

            {/* 截图缩略预览区 */}
            {session?.imageDataUrl && (
                <div className="px-3 py-2 border-b border-line bg-bg-0/60 shrink-0 flex items-center justify-center">
                    <img
                        src={session.imageDataUrl}
                        alt=""
                        className="max-h-[120px] max-w-full object-contain rounded border border-line"
                    />
                </div>
            )}

            {/* 对话主体区 */}
            <div ref={scrollRef} className="flex-1 min-h-0 overflow-y-auto custom-scrollbar p-3 flex flex-col gap-3 select-text">
                {session?.status === "missing_key" ? (
                    <div className="m-auto max-w-[300px] p-4 rounded-panel bg-bg-2 border border-line flex flex-col items-center text-center gap-2">
                        <AlertCircle className="w-5 h-5 text-warn" />
                        <span className="text-[13px] font-bold">{t("ai_translate.missing_key_title")}</span>
                        <span className="text-[11.5px] text-muted leading-relaxed">
                            {t("ai_translate.missing_key_desc")}
                        </span>
                        <button
                            type="button"
                            onClick={openSettings}
                            className="mt-1 h-8 px-3.5 rounded-btn bg-accent text-on-accent text-[12px] font-semibold hover:bg-[var(--accent-press)] transition-colors inline-flex items-center gap-1.5"
                        >
                            <Settings size={13} />
                            {t("ai_translate.open_settings")}
                        </button>
                    </div>
                ) : (
                    <>
                        {history.length === 0 && (
                            <div className="flex flex-col gap-2 py-2">
                                <span className="text-[11.5px] text-muted">{t("ai_ask.empty_hint")}</span>
                                <div className="flex flex-wrap gap-1.5">
                                    {quickPrompts.map((p) => (
                                        <button
                                            key={p}
                                            type="button"
                                            onClick={() => sendQuestion(p)}
                                            className="px-2.5 py-1.5 rounded-btn bg-bg-2 border border-line hover:border-accent/50 hover:text-accent text-[11.5px] text-ink transition-colors text-left"
                                        >
                                            {p}
                                        </button>
                                    ))}
                                </div>
                            </div>
                        )}

                        {history.map((turn, i) => (
                            <div
                                key={i}
                                className={`flex flex-col gap-1 ${
                                    turn.role === "user" ? "items-end" : "items-start"
                                }`}
                            >
                                <div
                                    className={`max-w-[92%] rounded-panel px-3 py-2 text-[12.5px] leading-relaxed ${
                                        turn.role === "user"
                                            ? "bg-accent text-on-accent"
                                            : "bg-bg-2 border border-line text-ink"
                                    }`}
                                >
                                    {turn.role === "assistant" ? (
                                        <div className="prose prose-invert max-w-none text-[12.5px] leading-relaxed [&_p]:my-1 [&_ul]:my-1 [&_ul]:pl-4 [&_li]:list-disc [&_strong]:text-ink">
                                            <ReactMarkdown>{turn.content}</ReactMarkdown>
                                        </div>
                                    ) : (
                                        <span className="whitespace-pre-wrap">{turn.content}</span>
                                    )}
                                </div>
                                {turn.role === "assistant" && (
                                    <button
                                        type="button"
                                        onClick={() => copyReply(turn.content)}
                                        className="px-1.5 py-0.5 text-[10.5px] text-muted hover:text-ink inline-flex items-center gap-1 transition-colors"
                                    >
                                        <Copy size={11} />
                                        {t("scrolling_preview.copy")}
                                    </button>
                                )}
                            </div>
                        ))}

                        {sending && (
                            <div className="self-start px-3 py-2 rounded-panel bg-bg-2 border border-line inline-flex items-center gap-2 text-[12px] text-muted">
                                <Loader2 className="w-3.5 h-3.5 text-accent animate-spin" />
                                {t("ai_ask.thinking")}
                            </div>
                        )}

                        {error && (
                            <div className="p-2.5 rounded-btn bg-bad-soft border border-bad/35 text-[11.5px] text-bad flex flex-col gap-1.5">
                                <span className="break-words">{error}</span>
                                <button
                                    type="button"
                                    onClick={openSettings}
                                    className="self-start underline text-[11px] font-semibold"
                                >
                                    {t("ai_translate.open_settings")}
                                </button>
                            </div>
                        )}
                    </>
                )}
            </div>

            {/* 底部附加提问输入栏 */}
            {session?.status !== "missing_key" && (
                <div className="p-2.5 border-t border-line bg-bg-1/90 flex items-end gap-2 shrink-0">
                    <textarea
                        ref={inputRef}
                        rows={2}
                        value={input}
                        onChange={(e) => setInput(e.target.value)}
                        onKeyDown={(e) => {
                            if (e.key === "Enter" && !e.shiftKey) {
                                e.preventDefault();
                                sendQuestion();
                            }
                        }}
                        placeholder={t("ai_ask.input_placeholder")}
                        className="flex-1 bg-bg-3 border border-line rounded-btn px-2.5 py-1.5 text-[12.5px] text-ink outline-none focus:border-accent transition-colors placeholder:text-faint resize-none"
                    />
                    <button
                        type="button"
                        disabled={!input.trim() || sending}
                        onClick={() => sendQuestion()}
                        className="h-9 w-9 rounded-btn bg-accent text-on-accent flex items-center justify-center hover:bg-[var(--accent-press)] transition-colors disabled:opacity-45 shrink-0"
                    >
                        <Send size={15} />
                    </button>
                </div>
            )}
        </div>
    );
};

export default AiAskWindow;
