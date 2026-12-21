import React, { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { AlertCircle, Copy, Eye, EyeOff, GripHorizontal, Loader2, Settings, Sparkles, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useAppStore } from "../../store/useAppStore";

interface TranslateBlock {
    source: string;
    translated: string;
    x: number;
    y: number;
    width: number;
    height: number;
}

interface TranslateSessionPayload {
    status: "loading" | "ok" | "missing_key" | "no_text" | "error";
    imageDataUrl: string;
    logicalWidth: number;
    logicalHeight: number;
    model: string;
    targetLang: string;
    blocks: TranslateBlock[];
    fullTranslated: string;
    message: string;
    durationMs: number;
}

const TranslateOverlayWindow: React.FC = () => {
    const { t } = useTranslation();
    const { showHUD } = useAppStore();
    const [session, setSession] = useState<TranslateSessionPayload | null>(null);
    const [showOriginal, setShowOriginal] = useState(false);

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if (e.key === "Escape") {
                getCurrentWindow().close();
            }
        };
        window.addEventListener("keydown", onKeyDown);

        const unlistenPromise = (async () => {
            const existing = await invoke<TranslateSessionPayload | null>("get_last_translate_session");
            if (existing) setSession(existing);
            const { listen } = await import("@tauri-apps/api/event");
            return await listen<TranslateSessionPayload>("ai://translate-data", (ev) => {
                setSession(ev.payload);
            });
        })();

        return () => {
            window.removeEventListener("keydown", onKeyDown);
            unlistenPromise.then((u) => u()).catch(() => {});
        };
    }, []);

    const close = () => getCurrentWindow().close();

    const startDrag = (e: React.MouseEvent) => {
        if (e.button === 0) {
            getCurrentWindow().startDragging();
        }
    };

    const copyText = async (text: string) => {
        if (!text.trim()) return;
        try {
            await navigator.clipboard.writeText(text);
            showHUD(t("hud.copied"), "copy");
        } catch {
            showHUD(t("ocr_result.copy_failed"), "error");
        }
    };

    const openSettings = async () => {
        await invoke("open_ai_settings_window");
        await close();
    };

    const askAiAboutThis = async () => {
        try {
            await invoke("open_translate_in_ai_ask");
        } catch (err) {
            showHUD(String(err), "error");
        }
    };

    const medianHeight = useMemo(() => {
        if (!session?.blocks.length) return 18;
        const sorted = session.blocks.map((b) => b.height).sort((a, b) => a - b);
        return sorted[Math.floor(sorted.length / 2)] || 18;
    }, [session?.blocks]);

    const baseW = Math.max(session?.logicalWidth || 1, 1);
    const baseH = Math.max(session?.logicalHeight || 1, 1);
    const hasBlocks = !!session && session.status === "ok" && session.blocks.length > 0;

    return (
        <div className="w-full h-full relative overflow-hidden rounded-lg border border-accent/45 shadow-2xl bg-bg-0 select-none flex flex-col">
            {/* 独立顶栏（可拖拽移动窗口，绝不遮挡下方原图与第一行译文） */}
            <div
                onMouseDown={startDrag}
                className="h-9 px-2 border-b border-line bg-bg-1/95 flex items-center justify-between gap-1.5 shrink-0 cursor-move"
            >
                <div className="inline-flex items-center gap-1.5 min-w-0">
                    <GripHorizontal className="w-3.5 h-3.5 text-muted shrink-0" />
                    <span className="text-[11px] font-semibold text-ink truncate">
                        {session?.status === "loading"
                            ? t("ai_translate.translating")
                            : t("ai_translate.title")}
                    </span>
                </div>

                <div
                    onMouseDown={(e) => e.stopPropagation()}
                    className="flex items-center gap-1 shrink-0"
                >
                    {hasBlocks && (
                        <>
                            <button
                                type="button"
                                onClick={() => setShowOriginal((v) => !v)}
                                title={t("ai_translate.toggle_original")}
                                className="px-2 py-1 rounded-btn bg-bg-2 border border-line text-[11px] font-semibold text-ink hover:text-accent transition-colors inline-flex items-center gap-1"
                            >
                                {showOriginal ? <EyeOff size={12} /> : <Eye size={12} />}
                                {showOriginal ? t("ai_translate.show_translated") : t("ai_translate.peek_original")}
                            </button>
                            <button
                                type="button"
                                onClick={askAiAboutThis}
                                className="px-2 py-1 rounded-btn bg-bg-2 border border-line text-[11px] font-semibold text-ink hover:text-accent transition-colors inline-flex items-center gap-1"
                            >
                                <Sparkles size={12} />
                                {t("ai_translate.ask_ai")}
                            </button>
                            <button
                                type="button"
                                onClick={() => session && copyText(session.fullTranslated)}
                                className="px-2 py-1 rounded-btn bg-bg-2 border border-line text-[11px] font-semibold text-ink hover:text-accent transition-colors inline-flex items-center gap-1"
                            >
                                <Copy size={12} />
                                {t("ai_translate.copy_all")}
                            </button>
                        </>
                    )}
                    <button
                        type="button"
                        onClick={close}
                        className="w-6 h-6 rounded-btn bg-bg-2 border border-line flex items-center justify-center text-muted hover:text-ink transition-colors"
                    >
                        <X size={13} />
                    </button>
                </div>
            </div>

            {/* 下方正文区：原图 + 原位贴字译文覆盖层 */}
            <div className="flex-1 relative overflow-hidden">
                {session?.imageDataUrl && (
                    <img
                        src={session.imageDataUrl}
                        alt=""
                        draggable={false}
                        className="w-full h-full object-fill pointer-events-none"
                    />
                )}

            {/* 原位贴字译文覆盖层（微信截图翻译同款交互：点击单行复制、悬停查看英文原文） */}
            {hasBlocks && !showOriginal && (
                <div className="absolute inset-0 z-20 select-text">
                    {session.blocks.map((block, idx) => {
                        const leftPct = (block.x / baseW) * 100;
                        const topPct = (block.y / baseH) * 100;
                        const widthPct = (block.width / baseW) * 100;
                        const heightPct = (block.height / baseH) * 100;
                        const refH = block.height > medianHeight * 1.45 ? block.height : Math.min(block.height, medianHeight * 1.15);
                        const fontPx = Math.max(11, Math.min(Math.round(refH * 0.72), 26));

                        return (
                            <div
                                key={idx}
                                onClick={() => copyText(block.translated)}
                                title={block.source ? `${block.source}\n(${t("ai_translate.click_to_copy")})` : t("ai_translate.click_to_copy")}
                                style={{
                                    position: "absolute",
                                    left: `${leftPct}%`,
                                    top: `${topPct}%`,
                                    minWidth: `${widthPct}%`,
                                    maxWidth: `${Math.max(widthPct + 6, 98 - leftPct)}%`,
                                    minHeight: `${heightPct}%`,
                                    fontSize: `${fontPx}px`,
                                    lineHeight: 1.25,
                                }}
                                className="px-1.5 py-0.5 rounded-[4px] bg-[rgba(14,15,20,0.92)] text-[#f4f4f7] border border-white/12 hover:border-accent hover:bg-[rgba(22,23,32,0.97)] shadow-sm flex items-center cursor-pointer transition-colors break-words"
                            >
                                {block.translated}
                            </div>
                        );
                    })}
                </div>
            )}

            {/* 加载态：保持原图可见，叠加轻量呼吸遮罩 */}
            {(!session || session.status === "loading") && (
                <div className="absolute inset-0 z-30 bg-black/30 backdrop-blur-[1px] flex items-center justify-center">
                    <div className="float-win px-3.5 py-2 rounded-panel flex items-center gap-2">
                        <Loader2 className="w-4 h-4 text-accent animate-spin" />
                        <span className="text-[12px] font-semibold text-ink">
                            {t("ai_translate.translating")}
                        </span>
                    </div>
                </div>
            )}

            {/* 缺 API Key / 未检出文字 / 错误提示卡 */}
            {session && (session.status === "missing_key" || session.status === "error" || session.status === "no_text") && (
                <div className="absolute inset-0 z-30 bg-black/55 backdrop-blur-[2px] flex items-center justify-center p-3">
                    <div className="float-win max-w-[310px] rounded-panel p-3.5 flex flex-col items-center text-center gap-2">
                        <AlertCircle className="w-5 h-5 text-warn" />
                        <span className="text-[12.5px] font-bold text-ink">
                            {session.status === "missing_key"
                                ? t("ai_translate.missing_key_title")
                                : session.status === "no_text"
                                  ? t("ai_translate.no_text_title")
                                  : t("ai_translate.error_title")}
                        </span>
                        <span className="text-[11px] text-muted leading-relaxed break-words max-h-24 overflow-y-auto custom-scrollbar">
                            {session.status === "missing_key"
                                ? t("ai_translate.missing_key_desc")
                                : session.message}
                        </span>
                        {session.status !== "no_text" && (
                            <button
                                type="button"
                                onClick={openSettings}
                                className="mt-1 h-8 px-3 rounded-btn bg-accent text-on-accent text-[11.5px] font-semibold hover:bg-[var(--accent-press)] transition-colors inline-flex items-center gap-1.5"
                            >
                                <Settings size={13} />
                                {t("ai_translate.open_settings")}
                            </button>
                        )}
                    </div>
                </div>
            )}
            </div>
        </div>
    );
};

export default TranslateOverlayWindow;
