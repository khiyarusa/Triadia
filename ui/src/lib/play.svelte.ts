import { api, ApiError } from './api';
import { editor, setRightTab, toast } from './editor.svelte';
import { i18n } from './i18n.svelte';

function errText(e: unknown): string {
  if (e instanceof ApiError && e.busError) {
    return i18n.locale === 'fa' ? e.busError.messageFa : e.busError.messageEn;
  }
  return e instanceof Error ? e.message : i18n.t('editor.errorGeneric');
}

export async function startPlay(): Promise<boolean> {
  if (!editor.projectId || editor.playBusy) return false;
  editor.playBusy = true;
  try {
    await api.playStart(editor.projectId, {
      resolution: editor.playResolution,
      weakSimulation: editor.playWeakSimulation,
      perfOverlay: editor.playPerfOverlay,
      recordReplay: editor.playRecordReplay,
      aiDebug: editor.aiDebug,
      actor: { kind: 'user' }
    });
    editor.playRunning = true;
    editor.playCrashed = false;
    toast(i18n.t('play.running'), 'ok');
    return true;
  } catch (e) {
    toast(i18n.t('play.startFailed', { reason: errText(e) }), 'error');
    return false;
  } finally {
    editor.playBusy = false;
  }
}

export async function stopPlay(): Promise<void> {
  if (!editor.projectId || editor.playBusy) return;
  editor.playBusy = true;
  try {
    await api.playStop(editor.projectId);
    editor.playRunning = false;
    editor.playPid = 0;
    editor.playCrashed = false;
    editor.playMessageFa = i18n.t('play.stopped');
    editor.playMessageEn = i18n.t('play.stopped');
  } catch (e) {
    toast(errText(e), 'error');
  } finally {
    editor.playBusy = false;
  }
}

export async function restartPlay(): Promise<void> {
  if (editor.playRunning) await stopPlay();
  await startPlay();
}

export async function togglePlay(): Promise<void> {
  setRightTab('play');
  if (editor.playRunning) await stopPlay();
  else await startPlay();
}

export async function refreshPlayStatus() {
  if (!editor.projectId) return null;
  try {
    const status = await api.playStatus(editor.projectId);
    editor.playRunning = status.running;
    editor.playPid = status.pid ?? 0;
    editor.playCrashed = status.crashed;
    editor.playMessageFa = status.messageFa;
    editor.playMessageEn = status.messageEn;
    if (status.resolution) editor.playResolution = status.resolution;
    if (typeof status.weakSimulation === 'boolean') editor.playWeakSimulation = status.weakSimulation;
    let anim = editor.playAnimState;
    for (const line of status.lines ?? []) {
      const m = String(line.raw ?? '').match(/TRIADIA_ANIM_STATE:graph=([^:]+):[^>]+->([^:]+):/);
      if (m) anim = `${m[1]}:${m[2]}`;
    }
    editor.playAnimState = anim;
    return status;
  } catch {
    return null;
  }
}
