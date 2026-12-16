/**
 * The looper's feeds from the engine (LooperService): its state, its layers, their waveforms
 * and the saved projects. Each is stored and the strip asked to redraw.
 */

import { requestLooperRender } from "../looper/refresh.js";
import {
  parseLooperLayers,
  parseLooperProjects,
  parseLooperStatus,
  setLooperLayers,
  setLooperProjects,
  setLooperStatus,
  setLooperWaveforms,
} from "../looper/state.js";
import { showNotification } from "../notifications.js";
import type { IncomingPayload } from "./types.js";
import { tr } from "../i18n.js";

export function onLooperState(payload: IncomingPayload): void {
  setLooperStatus(parseLooperStatus(payload));
  requestLooperRender();
}

export function onLooperLayers(payload: IncomingPayload): void {
  setLooperLayers(parseLooperLayers(payload.layers));
  // Let shapeKey() decide whether a full DOM rebuild is needed so level/balance drags stay intact.
  requestLooperRender(false);
}

export function onLooperWaveforms(payload: IncomingPayload): void {
  setLooperWaveforms(payload);
  requestLooperRender();
}

export function onLooperProjects(payload: IncomingPayload): void {
  setLooperProjects(parseLooperProjects(payload.projects));
  requestLooperRender(true);
}

export function onLooperProjectSaved(payload: IncomingPayload): void {
  const title = typeof payload.title === "string" && payload.title ? payload.title : tr("common.loop");
  showNotification(tr("looper.savedInTheRiffLibrary", { title }));
}
