import React, { useEffect, useState } from "react";
import { CheckCircle2, Eye, EyeOff, Loader2, RotateCcw, Sparkles, XCircle } from "lucide-react";
import { motion } from "framer-motion";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { Panel, Row, SectionTitle, TextField } from "../atoms";
import { AiConfig, useAppStore } from "../../../store/useAppStore";

interface AiTestResult {
    ok: boolean;
    model: string;
    latencyMs: number;
    message: string;
}

const DEFAULT_AI_CONFIG: AiConfig = {
    base_url: "https://opencode.ai/inference/go/openai/v1",
    api_key: "",
    model: "deepseek-v4.1-flash",
    target_lang: "简体中文",
    system_prompt: "",
};

const MODEL_PRESETS = [
    { id: "deepseek-v4.1-flash", label: "DeepSeek V4.1 Flash" },
    { id: "deepseek-v4.1-flash-fast", label: "DeepSeek V4.1 Flash Fast" },
    { id: "glm-5.4", label: "GLM-5.4" },
    { id: "qwen3.8-flash", label: "Qwen3.8 Flash" },
];

const TARGET_LANGS = ["简体中文", "繁體中文", "English", "日本語"];

interface AiTabProps {
    config: any;
    fetchConfig: () => void;
}

const AiTab: React.FC<AiTabProps> = ({ config, fetchConfig }) => {
    const { t } = useTranslation();
    const { showHUD } = useAppStore();
    const [form, setForm] = useState<AiConfig>(() => ({
        ...DEFAULT_AI_CONFIG,
        ...(config?.ai || {}),
    }));
    const [showKey, setShowKey] = useState(false);
    const [testing, setTesting] = useState(false);
    const [saving, setSaving] = useState(false);
    const [testResult, setTestResult] = useState<AiTestResult | null>(null);

    useEffect(() => {
        if (config?.ai) {
            setForm({ ...DEFAULT_AI_CONFIG, ...config.ai });
        }
    }, [config?.ai]);

    const persist = async (next: AiConfig, silent = false) => {
        setSaving(true);
        try {
            await invoke("set_ai_config", { aiConfig: next });
            fetchConfig();
            if (!silent) {
                showHUD(t("hud.saved"), "success");
            }
        } catch (err) {
            showHUD(String(err), "error");
        } finally {
            setSaving(false);
        }
    };

    const handleTest = async () => {
        setTesting(true);
        setTestResult(null);
        await persist(form, true);
        try {
            const res = await invoke<AiTestResult>("test_ai_connection", { aiConfig: form });
            setTestResult(res);
        } catch (err) {
            setTestResult({
                ok: false,
                model: form.model,
                latencyMs: 0,
                message: String(err),
            });
        } finally {
            setTesting(false);
        }
    };

    const resetOpenCodeDefault = () => {
        const next = {
            ...form,
            base_url: DEFAULT_AI_CONFIG.base_url,
            model: DEFAULT_AI_CONFIG.model,
        };
        setForm(next);
        persist(next);
    };

    return (
        <motion.div
            key="ai"
            initial={{ y: 7 }}
            animate={{ y: 0 }}
            transition={{ duration: 0.18 }}
            className="max-w-[640px] flex flex-col gap-5"
        >
            <Panel className="p-4 flex items-start justify-between gap-3">
                <div className="flex items-start gap-3">
                    <div className="w-9 h-9 rounded-[10px] bg-accent-soft text-accent flex items-center justify-center shrink-0 mt-0.5">
                        <Sparkles className="w-4 h-4" />
                    </div>
                    <div className="flex flex-col gap-1">
                        <span className="text-[13px] font-bold text-ink">{t("settings.ai.banner_title")}</span>
                        <span className="text-[11.5px] text-muted leading-relaxed">
                            {t("settings.ai.banner_desc")}
                        </span>
                    </div>
                </div>
                <button
                    type="button"
                    onClick={resetOpenCodeDefault}
                    className="h-8 px-2.5 rounded-btn bg-bg-2 border border-line text-[11.5px] font-semibold text-muted hover:text-ink hover:border-line-2 transition-colors inline-flex items-center gap-1.5 shrink-0"
                >
                    <RotateCcw className="w-3.5 h-3.5" />
                    {t("settings.ai.reset_opencode")}
                </button>
            </Panel>

            <div>
                <SectionTitle>{t("settings.ai.section_endpoint")}</SectionTitle>

                <Row title={t("settings.ai.base_url")} hint={t("settings.ai.base_url_desc")}>
                    <TextField
                        mono
                        value={form.base_url}
                        onChange={(e) => setForm({ ...form, base_url: e.target.value })}
                        onBlur={() => persist(form, true)}
                        placeholder="https://opencode.ai/inference/go/openai/v1"
                        className="w-[310px]"
                    />
                </Row>

                <Row title={t("settings.ai.api_key")} hint={t("settings.ai.api_key_desc")}>
                    <div className="flex items-center gap-1.5">
                        <TextField
                            mono
                            type={showKey ? "text" : "password"}
                            value={form.api_key}
                            onChange={(e) => setForm({ ...form, api_key: e.target.value })}
                            onBlur={() => persist(form, true)}
                            placeholder="oc_sk_..."
                            className="w-[272px]"
                        />
                        <button
                            type="button"
                            onClick={() => setShowKey((v) => !v)}
                            title={showKey ? t("settings.ai.hide_key") : t("settings.ai.show_key")}
                            className="w-9 h-9 rounded-btn bg-bg-3 border border-line flex items-center justify-center text-muted hover:text-ink transition-colors"
                        >
                            {showKey ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                        </button>
                    </div>
                </Row>

                <Row title={t("settings.ai.model")} hint={t("settings.ai.model_desc")} align="start">
                    <div className="flex flex-col items-end gap-2">
                        <TextField
                            mono
                            value={form.model}
                            onChange={(e) => setForm({ ...form, model: e.target.value })}
                            onBlur={() => persist(form, true)}
                            placeholder="deepseek-v4.1-flash"
                            className="w-[260px]"
                        />
                        <div className="flex flex-wrap justify-end gap-1 max-w-[300px]">
                            {MODEL_PRESETS.map((preset) => {
                                const active = form.model === preset.id;
                                return (
                                    <button
                                        key={preset.id}
                                        type="button"
                                        onClick={() => {
                                            const next = { ...form, model: preset.id };
                                            setForm(next);
                                            persist(next, true);
                                        }}
                                        className={`px-2 py-0.5 rounded text-[11px] mono transition-colors border ${
                                            active
                                                ? "bg-accent-soft text-accent border-accent/40"
                                                : "bg-bg-2 text-muted border-line hover:text-ink"
                                        }`}
                                    >
                                        {preset.id}
                                    </button>
                                );
                            })}
                        </div>
                    </div>
                </Row>

                <Row title={t("settings.ai.target_lang")} hint={t("settings.ai.target_lang_desc")}>
                    <select
                        value={form.target_lang || "简体中文"}
                        onChange={(e) => {
                            const next = { ...form, target_lang: e.target.value };
                            setForm(next);
                            persist(next, true);
                        }}
                        className="h-9 bg-bg-3 border border-line rounded-btn px-3 text-[12.5px] text-ink outline-none focus:border-accent transition-colors cursor-pointer"
                    >
                        {TARGET_LANGS.map((lang) => (
                            <option key={lang} value={lang}>
                                {lang}
                            </option>
                        ))}
                    </select>
                </Row>

                <Row title={t("settings.ai.system_prompt")} hint={t("settings.ai.system_prompt_desc")} align="start" last>
                    <textarea
                        rows={3}
                        value={form.system_prompt}
                        onChange={(e) => setForm({ ...form, system_prompt: e.target.value })}
                        onBlur={() => persist(form, true)}
                        placeholder={t("settings.ai.system_prompt_placeholder")}
                        className="w-[310px] bg-bg-3 border border-line rounded-btn px-3 py-2 text-[12px] text-ink outline-none focus:border-accent transition-colors placeholder:text-faint resize-none"
                    />
                </Row>
            </div>

            <div className="flex items-center justify-between gap-3 pt-1">
                <div className="flex items-center gap-2 min-w-0">
                    {testResult && (
                        <div
                            className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-btn text-[11.5px] font-semibold border ${
                                testResult.ok
                                    ? "bg-ok-soft text-ok border-ok/30"
                                    : "bg-bad-soft text-bad border-bad/30"
                            }`}
                        >
                            {testResult.ok ? (
                                <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
                            ) : (
                                <XCircle className="w-3.5 h-3.5 shrink-0" />
                            )}
                            <span className="truncate max-w-[340px]">{testResult.message}</span>
                        </div>
                    )}
                </div>

                <div className="flex items-center gap-2 shrink-0">
                    <button
                        type="button"
                        onClick={() => persist(form)}
                        disabled={saving || testing}
                        className="h-9 px-3.5 rounded-btn bg-bg-3 border border-line text-[12.5px] font-semibold text-ink hover:border-line-2 transition-colors disabled:opacity-50"
                    >
                        {t("common.save")}
                    </button>
                    <button
                        type="button"
                        onClick={handleTest}
                        disabled={testing}
                        className="h-9 px-4 rounded-btn bg-accent text-on-accent text-[12.5px] font-semibold hover:bg-[var(--accent-press)] transition-colors inline-flex items-center gap-1.5 disabled:opacity-60"
                    >
                        {testing && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
                        {testing ? t("settings.ai.testing") : t("settings.ai.test_btn")}
                    </button>
                </div>
            </div>
        </motion.div>
    );
};

export default AiTab;
