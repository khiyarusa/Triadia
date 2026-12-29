<script lang="ts">
  import { onDestroy } from 'svelte';
  import { editor, refreshProject, runCommands, toast } from '../lib/editor.svelte';
  import { ApiError, api } from '../lib/api';
  import { i18n, localizedNumber, type TextKey } from '../lib/i18n.svelte';
  import { visionViewpoint } from '../lib/vision';
  import { viewportBridge } from '../lib/viewport-bridge';
  import type { AgentChatMessage, AgentConfig, AgentPlan, AgentSafetySummary, AgentStatus, AuditEntryView, SceneToolDef, VisionRun } from '../lib/types';

  const t = (key: TextKey, params?: Record<string, string | number>) => i18n.t(key, params);
  const project = $derived(editor.project);
  let status = $state<AgentStatus | null>(null);
  let messages = $state<AgentChatMessage[]>([]);
  let input = $state('');
  let busy = $state(false);
  let loading = $state(true);
  let streamingMessageId = $state('');
  let streamingChunks = $state<string[]>([]);
  let streamingText = $state('');
  let streamTimer: ReturnType<typeof setInterval> | null = null;
  let editDraft = $state<AgentPlan | null>(null);
  let deleteConfirm = $state(false);
  let lastDiff = $state<Record<string, unknown> | null>(null);
  let planError = $state('');
  let exportInfo = $state('');
  let tools = $state<SceneToolDef[]>([]);
  let toolId = $state('place_box');
  let toolArgs = $state('{"name":"Brief platform","position":[0,1,0],"size":[4,0.4,3],"color":"#4dd4c6"}');
  let toolBusy = $state(false);
  let toolResult = $state('');
  let toolConfirm = $state<{ tool: string; args: Record<string, unknown>; cost: number; messageFa: string; messageEn: string; summaryFa: string; summaryEn: string; licence: string } | null>(null);
  let visionViewpointId = $state('orbit');
  let visionBrief = $state('یک اتاق کوچک ۴×۴ با نور و نقطهٔ شروع بساز');
  let visionMaxIterations = $state(3);
  let visionMaxSteps = $state(10);
  let visionBudget = $state(80);
  let visionBusy = $state(false);
  let previewImage = $state('');
  let playImage = $state('');
  let visionInfo = $state('');
  let visionRun = $state<VisionRun | null>(null);
  let visionPixels = $state<{ iteration: number; pngBase64: string; hash: string }[]>([]);
  let visionError = $state('');
  let safety = $state<AgentSafetySummary | null>(null);
  let auditEntries = $state<AuditEntryView[]>([]);
  let auditVerified = $state(true);
  let auditFormat = $state('triadia-audit-v1');
  let showKillConfirm = $state(false);
  let rollbackTarget = $state<AuditEntryView | null>(null);
  let safetyBusy = $state(false);
  let auditInfo = $state('');

  const plans = $derived(project?.agent?.plans ?? []);
  const activePlan = $derived<AgentPlan | null>(
    plans.find((p) => p.id === project?.agent?.activePlanId) ?? plans[plans.length - 1] ?? null
  );
  const schemaVersion = $derived(project?.agent?.schemaVersion ?? 1);
  const examples: TextKey[] = ['agent.example.platform', 'agent.example.weak', 'agent.example.coop'];

  function clone<T>(v: T): T { return JSON.parse(JSON.stringify(v)) as T; }
  function errText(e: unknown): string {
    if (e instanceof ApiError && e.busError) return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
    return e instanceof Error ? e.message : t('editor.errorGeneric');
  }
  function msgText(m: AgentChatMessage): string {
    if (m.role === 'user') return m.text;
    if (i18n.locale === 'fa') return m.textFa || m.text;
    return m.textEn || m.text;
  }
  function displayText(m: AgentChatMessage): string {
    if (m.id === streamingMessageId) return streamingText;
    return msgText(m);
  }
  function stopStream() {
    if (streamTimer) { clearInterval(streamTimer); streamTimer = null; }
  }
  onDestroy(() => stopStream());
  function streamMessage(id: string, chunks: string[]) {
    stopStream();
    streamingMessageId = id;
    streamingChunks = chunks;
    streamingText = '';
    let idx = 0;
    streamTimer = setInterval(() => {
      if (idx >= streamingChunks.length) { stopStream(); streamingMessageId = ''; return; }
      streamingText += streamingChunks[idx];
      idx += 1;
    }, 28);
  }
  async function load() {
    if (!editor.projectId) return;
    loading = true;
    try {
      const st = await api.agentStatus();
      status = st;
      const res = await api.agentChatGet(editor.projectId);
      messages = res.messages;
      if (res.status) status = res.status;
      const tdefs = await api.agentTools(editor.projectId);
      tools = tdefs.tools;
      if (!tools.some((x) => x.id === toolId) && tools.length) toolId = tools[0].id;
      await refreshSafety();
    } catch (e) { toast(errText(e), 'error'); } finally { loading = false; }
  }
  $effect(() => { const id = editor.projectId; void id; void load(); });

  async function send() {
    if (!editor.projectId || busy || !input.trim()) return;
    busy = true;
    planError = '';
    const text = input.trim();
    const locale = i18n.locale;
    try {
      const res = await api.agentChat(editor.projectId, { message: text, locale });
      if (res.status) status = res.status;
      messages = res.messages;
      const last = res.messages[res.messages.length - 1];
      if (last && last.role === 'assistant') {
        const chunks = (locale === 'fa' ? res.chunksFa : res.chunksEn) ?? [];
        streamMessage(last.id, chunks.length ? chunks : [msgText(last)]);
      }
      input = '';
      await refreshProject();
    } catch (e) {
      planError = errText(e);
      toast(planError, 'error');
    } finally { busy = false; }
  }
  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); void send(); }
  }
  async function approve() {
    if (!editor.projectId || !activePlan || busy) return;
    busy = true;
    try {
      const res = await api.agentApprove(editor.projectId, activePlan.id);
      lastDiff = (res.diff as Record<string, unknown>) ?? null;
      await refreshProject();
      toast(t('agent.approvedToast'), 'ok');
    } catch (e) { planError = errText(e); toast(planError, 'error'); } finally { busy = false; }
  }
  async function reject() {
    if (!editor.projectId || !activePlan || busy) return;
    busy = true;
    try {
      await api.agentReject(editor.projectId, activePlan.id);
      await refreshProject();
      toast(t('agent.rejectedToast'), 'ok');
    } catch (e) { planError = errText(e); toast(planError, 'error'); } finally { busy = false; }
  }
  function openEdit() {
    if (!activePlan) return;
    planError = '';
    if (!['draft', 'approved'].includes(activePlan.status)) {
      planError = t('agent.errorEditBusy');
      toast(planError, 'error');
      return;
    }
    editDraft = clone(activePlan);
  }
  function reindexDraft() {
    if (!editDraft) return;
    editDraft.steps = editDraft.steps.map((s, i) => ({ ...s, index: i + 1 }));
  }
  function removeDraftStep(id: string) {
    if (!editDraft) return;
    editDraft.steps = editDraft.steps.filter((s) => s.id !== id);
    reindexDraft();
  }
  function toggleDraftSkip(id: string) {
    if (!editDraft) return;
    const step = editDraft.steps.find((s) => s.id === id);
    if (!step) return;
    step.status = step.status === 'skipped' ? 'pending' : 'skipped';
  }
  async function saveEdit() {
    if (!editor.projectId || !editDraft || busy) return;
    busy = true;
    try {
      await api.agentEditPlan(editor.projectId, clone(editDraft));
      editDraft = null;
      await refreshProject();
      toast(t('agent.editSavedToast'), 'ok');
    } catch (e) { planError = errText(e); toast(planError, 'error'); } finally { busy = false; }
  }
  async function runNext() {
    if (!editor.projectId || !activePlan || busy) return;
    busy = true;
    planError = '';
    try {
      const res = await api.agentRunStep(editor.projectId, activePlan.id);
      if (res.diff) lastDiff = res.diff as Record<string, unknown>;
      await refreshProject();
      toast(res.done ? t('agent.saved') : t('agent.stepDoneToast'), 'ok');
    } catch (e) {
      planError = errText(e);
      lastDiff = null;
      try { await refreshProject(); } catch { /* ignore */ }
      toast(planError, 'error');
    } finally { busy = false; }
  }
  async function action(what: string, stepId?: string) {
    if (!editor.projectId || !activePlan || busy) return;
    busy = true;
    planError = '';
    try {
      const res = await api.agentAction(editor.projectId, { planId: activePlan.id, action: what, stepId });
      await refreshProject();
      const key: Record<string, TextKey> = {
        pause: 'agent.pausedToast', resume: 'agent.resumedToast', cancel: 'agent.cancelledToast',
        'undo-all': 'agent.undoAllToast', 'retry-step': 'agent.retryToast'
      };
      toast(t(key[what] ?? 'agent.saved', { n: res.undone ?? 0 }), 'ok');
    } catch (e) { planError = errText(e); toast(planError, 'error'); } finally { busy = false; }
  }
  async function exportChat() {
    if (!editor.projectId) return;
    try {
      const res = await api.agentChatExport(editor.projectId);
      const blob = new Blob([JSON.stringify(res, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `agent-chat-${editor.projectId}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      exportInfo = t('agent.exportedAt', { count: res.messageCount });
      toast(t('agent.exported'), 'ok');
    } catch (e) { toast(errText(e), 'error'); }
  }
  async function confirmDelete() {
    if (!editor.projectId || busy) return;
    busy = true;
    try {
      const res = await api.agentChatDelete(editor.projectId);
      messages = res.messages ?? [];
      deleteConfirm = false;
      stopStream();
      streamingMessageId = '';
      toast(t('agent.deleted'), 'ok');
    } catch (e) { toast(errText(e), 'error'); } finally { busy = false; }
  }
  async function refreshSafety() {
    if (!editor.projectId) return;
    try {
      const sum = await api.agentSafety(editor.projectId);
      safety = sum;
      const a = await api.agentAudit(editor.projectId);
      auditEntries = a.entries;
      auditVerified = a.verified;
      auditFormat = a.format;
    } catch { /* ignore safety refresh errors */ }
  }
  function agentDraft(): AgentConfig {
    const base: AgentConfig = project?.agent ? clone(project.agent) : { schemaVersion: 1, plans: [], activePlanId: '' };
    if (!base.safety) {
      const s = safety;
      base.safety = s ? { permissions: clone(s.permissions), budgets: clone(s.budgets) } : { permissions: { read: true, edit: true, downloadInstall: false, destructive: true, spend: true }, budgets: { projectTokens: 2000, sessionTokens: 500, sessionSecs: 300 } };
    }
    return base;
  }
  async function saveSafety(cfg: AgentConfig) {
    if (!editor.projectId) return;
    safetyBusy = true;
    try {
      const ok = await runCommands([{ type: 'setAgentConfig', agent: cfg }] as never);
      if (ok) { await refreshSafety(); toast(t('agent.savedSafety'), 'ok'); }
    } finally { safetyBusy = false; }
  }
  function toggleTier(tier: string, value: boolean) {
    const cfg = agentDraft();
    const perms = cfg.safety!.permissions as unknown as Record<string, boolean>;
    const key = tier === 'download_install' ? 'downloadInstall' : tier;
    perms[key] = value;
    void saveSafety(cfg);
  }
  function updateBudget(field: 'projectTokens' | 'sessionTokens' | 'sessionSecs', value: number) {
    const cfg = agentDraft();
    (cfg.safety!.budgets as unknown as Record<string, number>)[field] = value;
    void saveSafety(cfg);
  }
  async function killAssistant() {
    if (!editor.projectId || safetyBusy) return;
    safetyBusy = true;
    try {
      const res = await api.agentKill(editor.projectId);
      showKillConfirm = false;
      await refreshSafety();
      toast(res.messageFa && i18n.locale === 'fa' ? res.messageFa : res.messageEn, 'ok');
    } catch (e) { toast(errText(e), 'error'); } finally { safetyBusy = false; }
  }
  async function resetSession() {
    if (!editor.projectId || safetyBusy) return;
    safetyBusy = true;
    try {
      const res = await api.agentSessionReset(editor.projectId);
      await refreshSafety();
      toast(res.messageFa && i18n.locale === 'fa' ? res.messageFa : res.messageEn, 'ok');
    } catch (e) { toast(errText(e), 'error'); } finally { safetyBusy = false; }
  }
  async function verifyAudit() {
    if (!editor.projectId || safetyBusy) return;
    safetyBusy = true;
    try {
      const res = await api.agentAuditVerify(editor.projectId);
      auditVerified = res.verified;
      auditInfo = i18n.locale === 'fa' ? res.messageFa : res.messageEn;
      toast(auditVerified ? t('agent.auditVerifyToast') : t('agent.auditVerifyBad'), auditVerified ? 'ok' : 'error');
    } catch (e) { toast(errText(e), 'error'); } finally { safetyBusy = false; }
  }
  async function exportAudit() {
    if (!editor.projectId) return;
    try {
      const res = await api.agentAuditExport(editor.projectId);
      const blob = new Blob([JSON.stringify(res, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `agent-audit-${editor.projectId}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
      auditInfo = t('agent.auditExportInfo', { count: res.count, format: res.format });
      toast(t('agent.auditExportInfo', { count: res.count, format: res.format }), 'ok');
    } catch (e) { toast(errText(e), 'error'); }
  }
  async function confirmRollback() {
    if (!editor.projectId || !rollbackTarget || safetyBusy) return;
    safetyBusy = true;
    try {
      const res = await api.agentAuditRollback(editor.projectId, rollbackTarget.id);
      rollbackTarget = null;
      await refreshProject();
      await refreshSafety();
      auditInfo = t('agent.auditRollbackDone', { undone: res.undone });
      toast(auditInfo, 'ok');
    } catch (e) { toast(t('agent.auditRollbackFailed'), 'error'); safetyBusy = false; }
    safetyBusy = false;
  }
  async function runTool(preview: boolean) {
    if (!editor.projectId || toolBusy) return;
    toolBusy = true;
    toolResult = '';
    try {
      let args: Record<string, unknown> = {};
      try { args = JSON.parse(toolArgs || '{}'); } catch { throw new Error(i18n.locale === 'fa' ? 'آرگومان‌ها JSON معتبر نیستند.' : 'Arguments are not valid JSON.'); }
      const res = await api.agentToolRun(editor.projectId, { tool: toolId, args, preview });
      toolConfirm = null;
      if (preview) {
        const pd = (res.preview ?? {}) as Record<string, unknown>;
        const d = ((pd['diff'] ?? pd) ?? {}) as Record<string, unknown>;
        toolResult = t('agent.toolPreviewResult', {
          added: Array.isArray(d['addedNodes']) ? (d['addedNodes'] as unknown[]).length : 0,
          removed: Array.isArray(d['removedNodes']) ? (d['removedNodes'] as unknown[]).length : 0,
          fields: Array.isArray(d['changedFields']) ? (d['changedFields'] as unknown[]).length : 0
        });
      } else {
        await refreshProject();
        const a = (res.audit ?? {}) as Record<string, unknown>;
        toolResult = t('agent.toolRunResult', {
          tool: toolId, hash: String(res.hash ?? '').slice(0, 12),
          auditTool: String(a['tool'] ?? ''), cost: String(a['tokenCost'] ?? '')
        });
        toast(t('agent.toolRunToast'), 'ok');
      }
    } catch (e) {
      if (!preview && e instanceof ApiError && e.busError?.code === 'CONFIRMATION_REQUIRED') {
        let pvData: Record<string, unknown> | null = null;
        try {
          let args2: Record<string, unknown> = {};
          try { args2 = JSON.parse(toolArgs || '{}'); } catch { args2 = {}; }
          const pv = await api.agentToolRun(editor.projectId, { tool: toolId, args: args2, preview: true });
          const pd = (pv.preview ?? {}) as Record<string, unknown>;
          pvData = ((pd['diff'] ?? pd) ?? {}) as Record<string, unknown>;
        } catch { pvData = null; }
        const def = tools.find((x) => x.id === toolId);
        toolConfirm = {
          tool: toolId, args: (() => { try { return JSON.parse(toolArgs || '{}'); } catch { return {}; } })(),
          cost: def?.costTokens ?? 0,
          messageFa: e.busError.messageFa, messageEn: e.busError.messageEn,
          summaryFa: String(pvData?.['summaryFa'] ?? ''), summaryEn: String(pvData?.['summaryEn'] ?? ''),
          licence: toolId.startsWith('download') || toolId.startsWith('install') ? String(t('agent.confirmLicence', { licence: 'CC0/allowed source required' })) : (i18n.locale === 'fa' ? 'بدون تغییر دارایی یا مجوز' : 'no asset/licence changes')
        };
        toolResult = i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
        return;
      }
      toolResult = errText(e); toast(toolResult, 'error');
    } finally { toolBusy = false; }
  }
  async function confirmToolRun() {
    if (!editor.projectId || !toolConfirm || toolBusy) return;
    toolBusy = true;
    try {
      const res = await api.agentToolRun(editor.projectId, { tool: toolConfirm.tool, args: toolConfirm.args, confirmed: true });
      toolConfirm = null;
      await refreshProject();
      await refreshSafety();
      const a = (res.audit ?? {}) as Record<string, unknown>;
      toolResult = t('agent.toolRunResult', { tool: toolId, hash: String(res.hash ?? '').slice(0, 12), auditTool: String(a['tool'] ?? ''), cost: String(a['tokenCost'] ?? '') });
      toast(t('agent.toolRunToast'), 'ok');
    } catch (e) { toolResult = errText(e); toast(toolResult, 'error'); } finally { toolBusy = false; }
  }
  async function capturePreview() {
    if (!editor.projectId || visionBusy) return;
    visionBusy = true;
    visionError = '';
    try {
      const vp = visionViewpoint(project, visionViewpointId);
      if (!vp) throw new Error(t('agent.visionCaptureError'));
      viewportBridge.setCutsceneCamera(vp.position, vp.target, vp.fov);
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
      const dataUrl = viewportBridge.capture(true);
      if (!dataUrl) throw new Error(t('agent.visionCaptureError'));
      const b64 = dataUrl.split(',')[1] ?? '';
      const res = await api.agentVisionCapturePreview(editor.projectId, { viewpoint: visionViewpointId, pngBase64: b64 });
      previewImage = dataUrl;
      visionInfo = t('agent.visionCaptureInfo', { source: 'Three.js preview', viewpoint: visionViewpointId, bytes: res.bytes, hash: res.hash.slice(0, 12) });
    } catch (e) { visionError = errText(e); toast(visionError, 'error'); } finally { visionBusy = false; }
  }
  async function capturePlay() {
    if (!editor.projectId || visionBusy) return;
    visionBusy = true;
    visionError = '';
    try {
      const res = await api.agentVisionCapturePlay(editor.projectId, visionViewpointId);
      playImage = `data:image/png;base64,${res.pngBase64}`;
      visionInfo = t('agent.visionCaptureInfo', { source: 'Godot Play', viewpoint: visionViewpointId, bytes: res.bytes, hash: res.hash.slice(0, 12) });
      visionPixels = [{ iteration: 0, pngBase64: res.pngBase64, hash: res.hash }];
    } catch (e) { visionError = errText(e); toast(visionError, 'error'); } finally { visionBusy = false; }
  }
  async function runVision() {
    if (!editor.projectId || visionBusy) return;
    visionBusy = true;
    visionError = '';
    try {
      const res = await api.agentVisionLoop(editor.projectId, {
        brief: visionBrief, viewpoint: visionViewpointId,
        maxIterations: Number(visionMaxIterations), maxSteps: Number(visionMaxSteps),
        budgetTokens: Number(visionBudget), locale: i18n.locale
      });
      visionRun = res.run;
      visionPixels = res.pixels ?? [];
      if (visionPixels.length) playImage = `data:image/png;base64,${visionPixels[visionPixels.length - 1].pngBase64}`;
      await refreshProject();
      toast(t('agent.visionCreatedToast'), 'ok');
    } catch (e) { visionError = errText(e); toast(visionError, 'error'); } finally { visionBusy = false; }
  }
  const visionStatusKey = (s: string): TextKey =>
    `agent.visionStatus.${['done','stopped','max_iterations','budget_cap','failed'].includes(s) ? s : 'failed'}` as TextKey;
  const statusKey = (s: string): TextKey =>
    s === 'no_key' ? 'agent.status.no_key' : s === 'offline' ? 'agent.status.offline' : s === 'rate_limited' ? 'agent.status.rate_limited' : 'agent.status.ready';
  const planStatusKey = (s: string): TextKey => `agent.planStatus.${['draft','approved','running','paused','done','failed','cancelled','rejected'].includes(s) ? s : 'draft'}` as TextKey;
  const stepStatusKey = (s: string): TextKey => `agent.stepStatus.${['pending','running','done','failed','skipped'].includes(s) ? s : 'pending'}` as TextKey;
  const riskKey = (r: string): TextKey => `agent.risk.${['none','broad','delete','download'].includes(r) ? r : 'none'}` as TextKey;
  const stepGlyph = (s: string) => s === 'done' ? '✓' : s === 'running' ? '◐' : s === 'failed' ? '✗' : s === 'skipped' ? '−' : '○';
  const diffSummary = $derived.by(() => {
    if (!lastDiff) return '';
    const added = Array.isArray(lastDiff['addedNodes']) ? (lastDiff['addedNodes'] as unknown[]).length : 0;
    const removed = Array.isArray(lastDiff['removedNodes']) ? (lastDiff['removedNodes'] as unknown[]).length : 0;
    const fields = Array.isArray(lastDiff['changedFields']) ? (lastDiff['changedFields'] as unknown[]).length : 0;
    return `${t('agent.diffAdded')} ${added} · ${t('agent.diffRemoved')} ${removed} · ${t('agent.diffChanged')} ${fields}`;
  });
</script>

<div class="agent-panel" data-agent-panel>
  <p class="muted small">{t('agent.subtitle')}</p>

  {#if status}
    <div class="status-card state-{status.state}" data-agent-status={status.state} data-has-key={String(status.hasKey)} data-online={String(status.online)}>
      <div class="status-head"><strong>{t('agent.assistant')}</strong><span class="badge">{t(statusKey(status.state))}</span></div>
      <p class="small">{i18n.locale === 'fa' ? status.messageFa : status.messageEn}</p>
      <p class="muted tiny">{t('agent.providerNote')}</p>
    </div>
  {/if}

  <section class="ag-section" data-agent-chat>
    <div class="section-head">
      <h4>{t('agent.chatTitle')}</h4>
      <div class="row-actions">
        <button class="mini" data-agent-export disabled={busy || messages.length === 0} onclick={exportChat}>{t('agent.export')}</button>
        <button class="mini danger" data-agent-delete disabled={busy || messages.length === 0} onclick={() => (deleteConfirm = true)}>{t('agent.deleteChat')}</button>
      </div>
    </div>
    {#if exportInfo}<p class="muted tiny" data-agent-export-info>{exportInfo}</p>{/if}
    {#if deleteConfirm}
      <div class="confirm-box" data-agent-delete-confirm-box>
        <p class="small">{t('agent.deleteConfirm')}</p>
        <div class="row-actions">
          <button class="mini danger" data-agent-delete-confirm disabled={busy} onclick={confirmDelete}>{t('agent.deleteYes')}</button>
          <button class="mini" data-agent-delete-cancel onclick={() => (deleteConfirm = false)}>{t('agent.cancel')}</button>
        </div>
      </div>
    {/if}
    <div class="messages" data-agent-messages>
      {#if loading}
        <p class="muted small">{t('app.loading')}</p>
      {:else if messages.length === 0}
        <p class="muted small" data-agent-empty>{t('agent.empty')}</p>
        <div class="examples">
          <span class="muted tiny">{t('agent.examples')}</span>
          {#each examples as ex}
            <button class="example-chip" data-agent-example={ex} onclick={() => (input = t(ex))}>{t(ex)}</button>
          {/each}
        </div>
      {:else}
        {#each messages as m (m.id)}
          <div class="msg msg-{m.role}" data-agent-message-role={m.role} data-agent-message-id={m.id} data-agent-message-kind={m.kind} dir="auto">
            <span class="msg-role">{m.role === 'user' ? t('agent.you') : m.role === 'assistant' ? t('agent.assistant') : t('agent.system')}</span>
            <div class="msg-body">{displayText(m)}</div>
            {#if m.planId && m.id === streamingMessageId}<span class="muted tiny">{t('agent.streaming')}</span>{/if}
          </div>
        {/each}
      {/if}
    </div>
    <div class="compose">
      <label class="field">
        <span>{t('agent.inputLabel')}</span>
        <textarea data-agent-chat-input rows="2" dir="auto" placeholder={t('agent.inputPlaceholder')} bind:value={input} onkeydown={onKeydown} disabled={busy}></textarea>
      </label>
      <button class="primary mini" data-agent-send disabled={busy || !input.trim()} onclick={send}>{busy ? t('agent.sending') : t('agent.send')}</button>
    </div>
    <p class="muted tiny">{t('agent.chatLocalNote')}</p>
  </section>

  <section class="ag-section" data-agent-plan-section>
    <div class="section-head">
      <h4>{t('agent.planTitle')}</h4>
      {#if activePlan}<span class="muted tiny">{t('agent.schemaNote', { schema: schemaVersion })}</span>{/if}
    </div>
    {#if planError}<p class="bad-text small" data-agent-plan-error>{planError}</p>{/if}
    {#if !activePlan}
      <p class="muted small" data-agent-no-plan>{t('agent.noPlan')}</p>
    {:else if editDraft}
      <div class="plan-card editing" data-agent-plan-editing>
        <div class="grid-2">
          <label class="field"><span>{t('agent.editTitleFa')}</span><input type="text" dir="auto" data-agent-edit-title-fa value={editDraft.titleFa} oninput={(e) => (editDraft && (editDraft.titleFa = e.currentTarget.value))} /></label>
          <label class="field"><span>{t('agent.editTitleEn')}</span><input type="text" dir="ltr" data-agent-edit-title-en value={editDraft.titleEn} oninput={(e) => (editDraft && (editDraft.titleEn = e.currentTarget.value))} /></label>
          <label class="field"><span>{t('agent.editGoalFa')}</span><input type="text" dir="auto" data-agent-edit-goal-fa value={editDraft.goalFa} oninput={(e) => (editDraft && (editDraft.goalFa = e.currentTarget.value))} /></label>
          <label class="field"><span>{t('agent.editGoalEn')}</span><input type="text" dir="ltr" data-agent-edit-goal-en value={editDraft.goalEn} oninput={(e) => (editDraft && (editDraft.goalEn = e.currentTarget.value))} /></label>
        </div>
        {#each editDraft.steps as step (step.id)}
          <div class="step-edit" data-agent-step-edit={step.id}>
            <div class="grid-2">
              <label class="field"><span>{t('agent.stepTitleFa')}</span><input type="text" dir="auto" data-agent-step-title-fa={step.id} value={step.titleFa} oninput={(e) => { if (editDraft) { const s = editDraft.steps.find((x) => x.id === step.id); if (s) s.titleFa = e.currentTarget.value; } }} /></label>
              <label class="field"><span>{t('agent.stepTitleEn')}</span><input type="text" dir="ltr" data-agent-step-title-en={step.id} value={step.titleEn} oninput={(e) => { if (editDraft) { const s = editDraft.steps.find((x) => x.id === step.id); if (s) s.titleEn = e.currentTarget.value; } }} /></label>
            </div>
            <div class="row-actions">
              <button class="mini" data-agent-step-skip={step.id} onclick={() => toggleDraftSkip(step.id)}>{step.status === 'skipped' ? t('agent.unskipStep') : t('agent.skipStep')}</button>
              <button class="mini danger" data-agent-step-delete={step.id} onclick={() => removeDraftStep(step.id)}>{t('agent.deleteStep')}</button>
            </div>
          </div>
        {/each}
        <div class="row-actions">
          <button class="primary mini" data-agent-save-edit disabled={busy || editDraft.steps.length === 0} onclick={saveEdit}>{t('agent.saveEdit')}</button>
          <button class="mini" data-agent-cancel-edit onclick={() => (editDraft = null)}>{t('agent.cancelEdit')}</button>
        </div>
      </div>
    {:else}
      <div class="plan-card" data-agent-plan={activePlan.id} data-agent-plan-status={activePlan.status}>
        <div class="plan-head">
          <div>
            <strong>{i18n.locale === 'fa' ? activePlan.titleFa : activePlan.titleEn}</strong>
            <p class="muted tiny" dir="auto">{i18n.locale === 'fa' ? activePlan.goalFa : activePlan.goalEn}</p>
          </div>
          <span class="badge status-{activePlan.status}" data-agent-plan-badge>{t(planStatusKey(activePlan.status))}</span>
        </div>
        <div class="plan-meta">
          <span>{t('agent.estimate')}: {t('agent.costTokens', { cost: localizedNumber(activePlan.estimatedCostTokens) })} · {t('agent.timeSecs', { time: localizedNumber(Math.round(activePlan.estimatedTimeSecs * 10) / 10) })}</span>
          {#each activePlan.riskFlags as r}<span class="chip risk">{t('agent.risk')}: {t(riskKey(r))}</span>{/each}
          {#if activePlan.riskFlags.length === 0}<span class="chip">{t(riskKey('none'))}</span>{/if}
        </div>
        <div class="progress" data-agent-progress data-done={String(activePlan.steps.filter((s) => s.status === 'done').length)} data-total={String(activePlan.steps.length)}>
          <span class="small">{t('agent.progress', { done: localizedNumber(activePlan.steps.filter((s) => s.status === 'done').length), total: localizedNumber(activePlan.steps.length) })}</span>
          <div class="bar"><i style={`width:${activePlan.steps.length ? (activePlan.steps.filter((s) => s.status === 'done').length / activePlan.steps.length) * 100 : 0}%`}></i></div>
        </div>
        <ol class="steps">
          {#each activePlan.steps as step (step.id)}
            <li class="step step-{step.status}" data-agent-step={step.id} data-agent-step-status={step.status} data-agent-step-tool={step.toolId} data-agent-step-risk={step.risk}>
              <div class="step-head">
                <span class="step-glyph">{stepGlyph(step.status)}</span>
                <strong class="step-title">{i18n.locale === 'fa' ? step.titleFa : step.titleEn}</strong>
                <span class="chip status">{t(stepStatusKey(step.status))}</span>
              </div>
              <p class="muted tiny" dir="auto">{i18n.locale === 'fa' ? step.noteFa : step.noteEn}</p>
              <div class="step-meta">
                <span class="chip" data-agent-tool>{t('agent.tool')}: {step.toolId}</span>
                <span class="chip">{t('agent.costTokens', { cost: localizedNumber(step.estimatedCostTokens) })}</span>
                {#if step.risk !== 'none'}<span class="chip risk" data-agent-step-risk-chip>{t(riskKey(step.risk))}</span>{/if}
                {#if step.commandKinds.length}
                  <span class="chip mono">{t('agent.commands')}: {step.commandKinds.join(', ')}</span>
                {:else}
                  <span class="chip">{t('agent.noCommands')}</span>
                {/if}
              </div>
              {#if step.errorFa || step.errorEn}
                <p class="bad-text small" data-agent-step-error>{i18n.locale === 'fa' ? step.errorFa : step.errorEn}</p>
              {/if}
              {#if step.status === 'failed'}
                <button class="mini" data-agent-retry-step={step.id} disabled={busy} onclick={() => action('retry-step', step.id)}>{t('agent.retry')}</button>
              {/if}
            </li>
          {/each}
        </ol>
        <div class="row-actions plan-actions">
          {#if activePlan.status === 'draft'}
            <button class="primary mini" data-agent-approve disabled={busy} onclick={approve}>{t('agent.approve')}</button>
            <button class="mini danger" data-agent-reject disabled={busy} onclick={reject}>{t('agent.reject')}</button>
          {/if}
          {#if activePlan.status === 'draft' || activePlan.status === 'approved'}
            <button class="mini" data-agent-edit disabled={busy} onclick={openEdit}>{t('agent.edit')}</button>
          {/if}
          {#if activePlan.status === 'approved' || activePlan.status === 'running'}
            <button class="primary mini" data-agent-run disabled={busy || activePlan.status === 'approved' && activePlan.steps.every((s) => s.status !== 'pending')} onclick={runNext}>{t('agent.runNext')}</button>
          {/if}
          {#if activePlan.status === 'approved' || activePlan.status === 'running'}
            <button class="mini" data-agent-pause disabled={busy} onclick={() => action('pause')}>{t('agent.pause')}</button>
          {/if}
          {#if activePlan.status === 'paused'}
            <button class="primary mini" data-agent-resume disabled={busy} onclick={() => action('resume')}>{t('agent.resume')}</button>
          {/if}
          {#if ['approved', 'running', 'paused'].includes(activePlan.status)}
            <button class="mini danger" data-agent-cancel-plan disabled={busy} onclick={() => action('cancel')}>{t('agent.cancelPlan')}</button>
          {/if}
          {#if activePlan.steps.some((s) => s.status === 'done')}
            <button class="mini" data-agent-undo-all disabled={busy} onclick={() => action('undo-all')}>{t('agent.undoAll')}</button>
          {/if}
        </div>
        {#if lastDiff}
          <div class="diff-box" data-agent-diff>
            <strong class="small">{t('agent.diffTitle')}</strong>
            <span class="small">{diffSummary}</span>
          </div>
        {/if}
        <p class="muted tiny">{t('agent.undoHint')}</p>
      </div>
    {/if}
  </section>

  <section class="ag-section" data-agent-tools-section>
    <h4>{t('agent.toolsTitle')}</h4>
    <div class="grid-2">
      <label class="field"><span>{t('agent.toolSelect')}</span>
        <select data-tool-select value={toolId} onchange={(e) => (toolId = e.currentTarget.value)}>
          {#each tools as tl}<option value={tl.id}>{i18n.locale === 'fa' ? tl.nameFa : tl.nameEn} ({tl.id})</option>{/each}
        </select>
      </label>
      <label class="field"><span>{t('agent.toolArgs')}</span><textarea rows="2" dir="ltr" data-tool-args bind:value={toolArgs}></textarea></label>
    </div>
    <div class="row-actions">
      <button class="mini" data-tool-preview disabled={toolBusy} onclick={() => runTool(true)}>{t('agent.toolPreview')}</button>
      <button class="primary mini" data-tool-run disabled={toolBusy} onclick={() => runTool(false)}>{t('agent.toolRun')}</button>
    </div>
    {#if toolResult}<p class="small" data-tool-result>{toolResult}</p>{/if}
    {#if toolConfirm}
      <div class="confirm-box" data-tool-confirm>
        <p class="small">{i18n.locale === 'fa' ? toolConfirm.messageFa : toolConfirm.messageEn}</p>
        <p class="small" data-tool-confirm-diff>{i18n.locale === 'fa' ? toolConfirm.summaryFa : toolConfirm.summaryEn}</p>
        <p class="small" data-tool-confirm-cost>{t('agent.confirmCost', { cost: localizedNumber(toolConfirm.cost) })}</p>
        <p class="small" data-tool-confirm-licence>{toolConfirm.licence}</p>
        <div class="row-actions">
          <button class="mini danger" data-tool-confirm-yes disabled={toolBusy} onclick={confirmToolRun}>{t('common.confirm')}</button>
          <button class="mini" data-tool-confirm-cancel onclick={() => (toolConfirm = null)}>{t('agent.cancel')}</button>
        </div>
      </div>
    {/if}
  </section>

  <section class="ag-section" data-agent-vision-section>
    <h4>{t('agent.visionTitle')}</h4>
    <label class="field"><span>{t('agent.visionBrief')}</span>
      <textarea rows="2" dir="auto" data-vision-brief placeholder={t('agent.visionBriefPlaceholder')} bind:value={visionBrief}></textarea>
    </label>
    <div class="grid-3">
      <label class="field"><span>{t('agent.visionViewpoint')}</span>
        <select data-vision-viewpoint value={visionViewpointId} onchange={(e) => (visionViewpointId = e.currentTarget.value)}>
          {#each ['top','front','player_eye','orbit'] as vp}<option value={vp}>{t(`agent.visionViewpoint.${vp}` as TextKey)}</option>{/each}
        </select>
      </label>
      <label class="field"><span>{t('agent.visionMaxIterations')}</span><input type="number" min="1" max="5" step="1" data-vision-max-iterations value={visionMaxIterations} onchange={(e) => (visionMaxIterations = Number(e.currentTarget.value))} /></label>
      <label class="field"><span>{t('agent.visionBudget')}</span><input type="number" min="1" max="500" step="5" data-vision-budget value={visionBudget} onchange={(e) => (visionBudget = Number(e.currentTarget.value))} /></label>
    </div>
    <div class="row-actions">
      <button class="mini" data-vision-capture-preview disabled={visionBusy} onclick={capturePreview}>{t('agent.visionCapturePreview')}</button>
      <button class="mini" data-vision-capture-play disabled={visionBusy} onclick={capturePlay}>{t('agent.visionCapturePlay')}</button>
      <button class="primary mini" data-vision-run disabled={visionBusy || !visionBrief.trim()} onclick={runVision}>{visionBusy ? t('agent.visionRunning') : t('agent.visionRun')}</button>
    </div>
    {#if visionError}<p class="bad-text small" data-vision-error>{visionError}</p>{/if}
    {#if visionInfo}<p class="muted tiny" data-vision-capture-info>{visionInfo}</p>{/if}
    {#if previewImage || playImage}
      <div class="vision-shots">
        {#if previewImage}<figure><img src={previewImage} alt={t('agent.visionPreviewAlt')} data-vision-preview-image /><figcaption>{t('agent.visionCapturePreview')}</figcaption></figure>{/if}
        {#if playImage}<figure><img src={playImage} alt={t('agent.visionPlayAlt')} data-vision-play-image data-vision-hash={visionPixels.length ? visionPixels[visionPixels.length - 1].hash : ''} /><figcaption>{t('agent.visionCapturePlay')}</figcaption></figure>{/if}
      </div>
    {/if}
    {#if visionRun}
      <div class="plan-card" data-vision-run={visionRun.id} data-vision-status={visionRun.status}>
        <div class="plan-head">
          <div><strong>{t('agent.visionLastRun')}</strong><p class="muted tiny" dir="auto">{visionRun.brief}</p></div>
          <span class="badge" data-vision-status-badge>{t(visionStatusKey(visionRun.status))}</span>
        </div>
        <div class="plan-meta"><span>{t('agent.visionTotalTokens', { tokens: localizedNumber(visionRun.totalTokens) })}</span><span>{t('agent.visionMaxIterations')}: {visionRun.maxIterations} · {t('agent.visionBudget')}: {visionRun.budgetTokens}</span></div>
        <ol class="steps">
          {#each visionRun.iterations as it (it.index)}
            <li class="step" data-vision-iter={String(it.index)} data-vision-iter-passed={String(it.passed)}>
              <div class="step-head"><span class="step-glyph">{it.passed ? '✓' : '○'}</span><strong>{t('agent.visionIteration', { n: it.index })}</strong><span class="chip">{it.passed ? t('agent.visionPassed') : t('agent.visionFailed')}</span></div>
              <div class="step-meta"><span class="chip mono">{t('agent.visionScreenshotHash')}: {it.screenshotHash.slice(0, 12)}</span><span class="chip">{it.screenshotBytes} bytes</span><span class="chip">{it.tokensSpent} {t('agent.visionTokens')}</span>{#if it.corrections.length}<span class="chip">{t('agent.visionCorrections')}: {it.corrections.length}</span>{/if}</div>
              <p class="small" dir="auto">{i18n.locale === 'fa' ? it.critiqueFa : it.critiqueEn}</p>
              <div class="vision-checks">
                {#each it.checks as ck}<span class="chip" class:ok-chip={ck.passed} class:bad-chip={!ck.passed}>{ck.passed ? '✓' : '✗'} {i18n.locale === 'fa' ? ck.labelFa : ck.labelEn}</span>{/each}
              </div>
            </li>
          {/each}
        </ol>
        <p class="muted tiny" data-vision-stop>{t('agent.visionStoppedReason')}: {i18n.locale === 'fa' ? visionRun.stoppedReasonFa : visionRun.stoppedReasonEn}</p>
        <p class="muted tiny">{t('agent.visionToleranceNote')}</p>
      </div>
    {:else}
      <p class="muted small" data-vision-no-run>{t('agent.visionNoRun')}</p>
    {/if}
  </section>

  <section class="ag-section" data-agent-safety>
    <h4>{t('agent.safetyTitle')}</h4>
    {#if safety}
      {#if safety.session.killed}
        <div class="confirm-box" data-agent-killed>
          <strong>{t('agent.killed')}</strong>
          <p class="small">{t('agent.killedNote')}</p>
          <button class="primary mini" data-agent-session-reset disabled={safetyBusy} onclick={resetSession}>{t('agent.newSession')}</button>
        </div>
      {/if}
      <div class="checks" data-agent-tiers>
        {#each safety.tiers as tier}
          <label class="check-row">
            <input type="checkbox" data-agent-tier={tier} checked={Boolean((safety.permissions as unknown as Record<string, boolean>)[tier === 'download_install' ? 'downloadInstall' : tier])} disabled={safetyBusy} onchange={(e) => toggleTier(tier, e.currentTarget.checked)} />
            <span>{t(`agent.tier.${tier}` as TextKey)}</span>
          </label>
        {/each}
      </div>
      <div class="grid-3">
        <label class="field"><span>{t('agent.budgetProject')}</span><input type="number" min="1" max="1000000" step="10" data-agent-budget-project value={safety.budgets.projectTokens} disabled={safetyBusy} onchange={(e) => updateBudget('projectTokens', Number(e.currentTarget.value))} /></label>
        <label class="field"><span>{t('agent.budgetSession')}</span><input type="number" min="1" max="1000000" step="10" data-agent-budget-session value={safety.budgets.sessionTokens} disabled={safetyBusy} onchange={(e) => updateBudget('sessionTokens', Number(e.currentTarget.value))} /></label>
        <label class="field"><span>{t('agent.budgetTime')}</span><input type="number" min="5" max="3600" step="5" data-agent-budget-time value={safety.budgets.sessionSecs} disabled={safetyBusy} onchange={(e) => updateBudget('sessionSecs', Number(e.currentTarget.value))} /></label>
      </div>
      <div class="usage" data-agent-usage>
        <div class="progress"><span class="small" data-agent-usage-project>{t('agent.usageProject', { used: localizedNumber(safety.projectUsedTokens), cap: localizedNumber(safety.budgets.projectTokens), pct: localizedNumber(safety.projectPercent) })}</span><div class="bar"><i class:warn={safety.projectPercent >= 80} style={`width:${Math.min(100, safety.projectPercent)}%`}></i></div></div>
        <div class="progress"><span class="small" data-agent-usage-session>{t('agent.usageSession', { used: localizedNumber(safety.sessionUsedTokens), cap: localizedNumber(safety.budgets.sessionTokens), pct: localizedNumber(safety.sessionPercent), elapsed: localizedNumber(safety.session.elapsedSecs), capSecs: localizedNumber(safety.budgets.sessionSecs), timePct: localizedNumber(safety.timePercent) })}</span><div class="bar"><i class:warn={safety.sessionPercent >= 80} style={`width:${Math.min(100, safety.sessionPercent)}%`}></i></div></div>
      </div>
      {#if safety.warnings.length}
        <div class="warn-list">
          {#each safety.warnings as w}
            <p class="small warn-text" data-agent-warning={w.scope} data-warning-threshold={String(w.threshold)}>{i18n.locale === 'fa' ? w.messageFa : w.messageEn}</p>
          {/each}
        </div>
      {/if}
      {#if !safety.session.killed}
        {#if !showKillConfirm}
          <div class="row-actions"><button class="mini danger" data-agent-kill disabled={safetyBusy} onclick={() => (showKillConfirm = true)}>{t('agent.kill')}</button></div>
        {:else}
          <div class="confirm-box" data-agent-kill-confirm>
            <p class="small">{t('agent.killConfirm')}</p>
            <div class="row-actions">
              <button class="mini danger" data-agent-kill-yes disabled={safetyBusy} onclick={killAssistant}>{t('agent.killYes')}</button>
              <button class="mini" data-agent-kill-cancel onclick={() => (showKillConfirm = false)}>{t('agent.cancel')}</button>
            </div>
          </div>
        {/if}
      {/if}

      <div class="audit-head">
        <strong class="small">{t('agent.auditTitle')}</strong>
        <span class="badge" data-agent-audit-verified={String(auditVerified)} class:bad-chip={!auditVerified} class:ok-chip={auditVerified}>{auditVerified ? t('agent.auditVerified', { count: localizedNumber(auditEntries.length) }) : t('agent.auditBroken')}</span>
      </div>
      <div class="row-actions">
        <button class="mini" data-agent-audit-verify disabled={safetyBusy} onclick={verifyAudit}>{t('agent.auditVerify')}</button>
        <button class="mini" data-agent-audit-export disabled={auditEntries.length === 0} onclick={exportAudit}>{t('agent.auditExport')}</button>
      </div>
      {#if auditInfo}<p class="muted tiny" data-agent-audit-info>{auditInfo}</p>{/if}
      {#if auditEntries.length === 0}
        <p class="muted small" data-agent-audit-empty>{t('agent.auditEmpty')}</p>
      {:else}
        <div class="audit-list" data-agent-audit-list>
          {#each [...auditEntries].reverse().slice(0, 12) as entry (entry.id)}
            <div class="audit-entry" data-agent-audit-entry={entry.id} data-audit-tool={entry.tool ?? ''} data-audit-actor={entry.actorKind}>
              <div class="audit-row"><strong class="small">{i18n.locale === 'fa' ? entry.labelFa : entry.labelEn}</strong><span class="chip">{entry.actorKind}{entry.tool ? ` · ${entry.tool}` : ''}{entry.tokenCost ? ` · ${entry.tokenCost}` : ''}</span></div>
              <div class="audit-meta"><code class="hash">{String(entry.entryHash ?? '').slice(0, 12)}</code><code class="hash">{String(entry.afterHash ?? '').slice(0, 10)}</code>{#if entry.tier}<span class="chip">{entry.tier}</span>{/if}</div>
              {#if entry.licenceSummary?.length}<p class="muted tiny" data-audit-licence>{entry.licenceSummary.join(' · ')}</p>{/if}
              <button class="mini" data-agent-audit-rollback={entry.id} disabled={safetyBusy} onclick={() => (rollbackTarget = entry)}>{t('agent.auditRollback')}</button>
            </div>
          {/each}
        </div>
      {/if}
      {#if rollbackTarget}
        <div class="confirm-box" data-agent-rollback-confirm>
          <p class="small">{t('agent.auditRollbackConfirm', {
            diff: `${i18n.locale === 'fa' ? rollbackTarget.labelFa : rollbackTarget.labelEn} · ${String(rollbackTarget.afterHash).slice(0, 10)}`,
            cost: localizedNumber(Number(rollbackTarget.tokenCost ?? 0)),
            licence: rollbackTarget.licenceSummary?.length ? rollbackTarget.licenceSummary.join(' | ') : (i18n.locale === 'fa' ? 'بدون تغییر دارایی یا مجوز' : 'no asset/licence changes')
          })}</p>
          <div class="row-actions">
            <button class="mini danger" data-agent-rollback-yes disabled={safetyBusy} onclick={confirmRollback}>{t('agent.auditRollbackYes')}</button>
            <button class="mini" data-agent-rollback-cancel onclick={() => (rollbackTarget = null)}>{t('agent.cancel')}</button>
          </div>
        </div>
      {/if}
    {/if}
  </section>
</div>

<style>
  .agent-panel { display: flex; flex-direction: column; gap: 12px; padding: 10px 12px 20px; min-width: 0; max-width: 100%; overflow-x: hidden; box-sizing: border-box; }
  .agent-panel * { min-width: 0; }
  .agent-panel :global(textarea), .agent-panel :global(input), .agent-panel :global(select) { max-width: 100%; box-sizing: border-box; color: inherit; background: rgba(127, 127, 127, 0.14); border: 1px solid rgba(127, 127, 127, 0.28); border-radius: 6px; padding: 4px 6px; }
  .status-card { display: flex; flex-direction: column; gap: 4px; padding: 10px; border-radius: 10px; border: 1px solid var(--border, #2a3440); background: rgba(255, 255, 255, 0.03); }
  .status-card.state-ready { border-color: rgba(110, 231, 168, 0.45); }
  .status-card.state-no_key, .status-card.state-offline, .status-card.state-rate_limited { border-color: rgba(255, 193, 7, 0.45); background: rgba(255, 193, 7, 0.08); }
  .status-head { display: flex; justify-content: space-between; align-items: center; }
  .status-card p { margin: 0; }
  .badge { font-size: 0.72rem; padding: 2px 8px; border-radius: 999px; background: rgba(77, 212, 198, 0.18); }
  .ag-section { display: flex; flex-direction: column; gap: 8px; padding: 10px; border: 1px solid var(--border, #2a3440); border-radius: 10px; background: var(--panel-2, rgba(255, 255, 255, 0.02)); }
  .ag-section h4 { margin: 0; font-size: 0.95rem; }
  .section-head { display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; }
  .messages { display: flex; flex-direction: column; gap: 8px; max-height: 280px; overflow-y: auto; padding: 4px; }
  .msg { display: flex; flex-direction: column; gap: 2px; padding: 8px 10px; border-radius: 10px; font-size: 0.82rem; line-height: 1.6; max-width: 96%; }
  .msg-user { align-self: flex-end; background: rgba(77, 212, 198, 0.16); }
  .msg-assistant { align-self: flex-start; background: rgba(255, 255, 255, 0.06); }
  .msg-system { align-self: stretch; background: rgba(255, 193, 7, 0.12); }
  .msg-role { font-size: 0.68rem; opacity: 0.65; }
  .msg-body { white-space: pre-wrap; overflow-wrap: anywhere; word-break: break-word; }
  .examples { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .example-chip { border: 1px solid rgba(255, 255, 255, 0.15); background: rgba(255, 255, 255, 0.05); color: inherit; border-radius: 999px; padding: 4px 10px; font-size: 0.75rem; cursor: pointer; }
  .compose { display: flex; flex-direction: column; gap: 6px; }
  .compose textarea { width: 100%; resize: vertical; min-height: 52px; font: inherit; }
  .row-actions { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .confirm-box { padding: 8px; border-radius: 8px; background: rgba(255, 120, 120, 0.12); display: flex; flex-direction: column; gap: 6px; }
  .plan-card { display: flex; flex-direction: column; gap: 8px; padding: 10px; border-radius: 10px; background: rgba(255, 255, 255, 0.04); }
  .plan-head { display: flex; justify-content: space-between; gap: 10px; align-items: flex-start; }
  .plan-head p { margin: 2px 0 0; }
  .plan-meta { display: flex; flex-wrap: wrap; gap: 6px; font-size: 0.75rem; align-items: center; }
  .chip { font-size: 0.7rem; padding: 2px 6px; border-radius: 6px; background: rgba(255, 255, 255, 0.08); overflow-wrap: anywhere; }
  .chip.risk { background: rgba(255, 193, 7, 0.2); }
  .chip.mono { direction: ltr; }
  .progress { display: flex; flex-direction: column; gap: 4px; }
  .bar { height: 6px; border-radius: 999px; background: rgba(255, 255, 255, 0.1); overflow: hidden; }
  .bar i { display: block; height: 100%; background: linear-gradient(90deg, #4dd4c6, #6ee7a8); }
  .steps { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 8px; }
  .step { display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 8px; border: 1px solid rgba(255, 255, 255, 0.08); background: rgba(0, 0, 0, 0.12); }
  .step-done { border-color: rgba(110, 231, 168, 0.4); }
  .step-failed { border-color: rgba(255, 138, 138, 0.5); }
  .step-skipped { opacity: 0.65; }
  .step-head { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .step-glyph { width: 16px; text-align: center; }
  .step-title { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .step p { margin: 0; }
  .step-meta { display: flex; flex-wrap: wrap; gap: 4px; }
  .step-edit { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 8px; background: rgba(0, 0, 0, 0.12); }
  .grid-2 { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 6px; }
  .field { display: flex; flex-direction: column; gap: 2px; font-size: 0.72rem; min-width: 0; }
  .field input, .field textarea { width: 100%; min-width: 0; }
  .diff-box { display: flex; flex-direction: column; gap: 2px; padding: 8px; border-radius: 8px; background: rgba(77, 212, 198, 0.12); }
  .ok-text { color: #6ee7a8; }
  .bad-text { color: #ff8a8a; }
  .vision-shots { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .vision-shots figure { margin: 0; display: flex; flex-direction: column; gap: 4px; }
  .vision-shots img { width: 100%; border-radius: 8px; border: 1px solid rgba(255, 255, 255, 0.12); display: block; }
  .vision-shots figcaption { font-size: 0.68rem; opacity: 0.7; }
  .vision-checks { display: flex; flex-wrap: wrap; gap: 4px; }
  .usage { display: flex; flex-direction: column; gap: 6px; }
  .bar i.warn { background: linear-gradient(90deg, #ffb703, #ff8a8a); }
  .warn-list { display: flex; flex-direction: column; gap: 2px; }
  .warn-text { color: #ffd166; margin: 0; }
  .audit-head { display: flex; justify-content: space-between; align-items: center; gap: 6px; flex-wrap: wrap; }
  .audit-list { display: flex; flex-direction: column; gap: 6px; max-height: 240px; overflow-y: auto; }
  .audit-entry { display: flex; flex-direction: column; gap: 4px; padding: 6px 8px; border-radius: 8px; background: rgba(0, 0, 0, 0.14); }
  .audit-row { display: flex; justify-content: space-between; gap: 6px; align-items: center; flex-wrap: wrap; }
  .audit-meta { display: flex; gap: 4px; align-items: center; flex-wrap: wrap; }
  .hash { font-size: 0.66rem; direction: ltr; opacity: 0.75; }
  .confirm-impact { margin: 4px 0 0; }
  .ok-chip { background: rgba(110, 231, 168, 0.16); }
  .bad-chip { background: rgba(255, 138, 138, 0.16); }
  .mini.danger { border-color: rgba(255, 120, 120, 0.4); }
</style>
