import { postMessage } from "./bridge.js";
import { importGeneratedCustomEffect, getCustomEffectEntry } from "./customEffects.js";
import { Features, isFeatureEnabled } from "./featureFlags.js";
import { showNotification } from "./notifications.js";
import { getApiBaseUrl } from "./apiConfig.js";
import { toneSharingFetch } from "./toneSharingPanel/api.js";
import type { GraphNode } from "./types.js";
import { arrayBufferToBase64, escapeHtml } from "./utils.js";
import { tr, trHtml } from "./i18n.js";

type ModuleNodeContext = {
  nodeId?: string;
  nodeLabel?: string;
  nodeCategory?: string;
  currentModuleName?: string;
  currentModuleResourceId?: string;
  currentModuleVersion?: string;
  currentParams?: Record<string, number>;
  existingCustomEffectId?: string;
  existingCustomEffectName?: string;
  descriptorSummary?: Record<string, unknown>;
};

type ModuleDesignPlan = {
  title: string;
  summary: string;
  assistantMessage: string;
  category: string;
  executionReadiness?: "executable" | "plan_only";
  parameters: Record<string, number>;
  questions: string[];
  tags: string[];
  limitations: string[];
  designHighlights: string[];
  promptDigest: string;
};

type DesignerMessage = {
  id: string;
  role: "user" | "assistant";
  content: string;
  createdAt: string;
};

type DesignerRevisionSummary = {
  id: string;
  title: string;
  summary: string;
  category: string;
  createdAt: string;
};

type DesignerRevisionDetail = DesignerRevisionSummary & {
  plan: ModuleDesignPlan;
  descriptorText: string;
  specText: string;
  manifest: Record<string, unknown>;
  moduleBase64: string;
};

type DesignerSession = {
  id: string;
  status: string;
  title: string | null;
  summary: string | null;
  nodeContext: ModuleNodeContext;
  currentPlan: ModuleDesignPlan | null;
  latestRevisionId: string | null;
  createdAt: string;
  updatedAt: string;
  messages: DesignerMessage[];
  revisions: DesignerRevisionSummary[];
};

type DesignerSessionResponse = {
  session: DesignerSession;
  latestRevision?: DesignerRevisionDetail;
};

type CachedDesignerSession = {
  contextKey: string;
  response: DesignerSessionResponse;
};

const modal = document.getElementById("custom-effect-designer-modal") as HTMLDivElement | null;
const subtitleElement = document.getElementById("custom-effect-designer-subtitle") as HTMLParagraphElement | null;
const threadElement = document.getElementById("custom-effect-designer-thread") as HTMLDivElement | null;
const inputElement = document.getElementById("custom-effect-designer-input") as HTMLTextAreaElement | null;
const statusElement = document.getElementById("custom-effect-designer-status") as HTMLDivElement | null;
const planElement = document.getElementById("custom-effect-designer-plan") as HTMLDivElement | null;
const revisionElement = document.getElementById("custom-effect-designer-revision") as HTMLDivElement | null;
const footerNoteElement = document.getElementById("custom-effect-designer-footer-note") as HTMLSpanElement | null;
const sendButton = document.getElementById("custom-effect-designer-send") as HTMLButtonElement | null;
const generateButton = document.getElementById("custom-effect-designer-generate") as HTMLButtonElement | null;
const downloadButton = document.getElementById("custom-effect-designer-download") as HTMLButtonElement | null;
const saveButton = document.getElementById("custom-effect-designer-save") as HTMLButtonElement | null;
const applyButton = document.getElementById("custom-effect-designer-apply") as HTMLButtonElement | null;

const sessionCacheByNodeId = new Map<string, CachedDesignerSession>();

const state: {
  node: GraphNode | null;
  response: DesignerSessionResponse | null;
  busy: boolean;
  statusMessage: string;
} = {
  node: null,
  response: null,
  busy: false,
  statusMessage: "",
};

function normaliseText(value: unknown, maxLength: number): string {
  if (typeof value !== "string") {
    return "";
  }
  // eslint-disable-next-line no-control-regex -- stripping control characters is the point
  return value.replace(/[\u0000-\u001f\u007f]+/g, " ").replace(/\s+/g, " ").trim().slice(0, maxLength);
}

function describeError(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  return typeof error === "string" ? error : tr("customEffects.unexpectedError");
}

function currentNodeLinkedEntry(node: GraphNode): ReturnType<typeof getCustomEffectEntry> {
  const customEffectId = node.config?.customEffectId ?? "";
  return customEffectId ? getCustomEffectEntry(customEffectId) : undefined;
}

function resolveCurrentModuleName(node: GraphNode): string {
  const resource = node.resources?.[0];
  if (!resource) {
    return node.displayName || node.id;
  }
  if (resource.resourceId) {
    return resource.resourceId;
  }
  if (resource.id) {
    return resource.id;
  }
  if (resource.filePath) {
    const parts = resource.filePath.replace(/\\/g, "/").split("/");
    return parts[parts.length - 1] ?? resource.filePath;
  }
  return node.displayName || node.id;
}

function buildNodeContext(node: GraphNode): ModuleNodeContext {
  const linkedEntry = currentNodeLinkedEntry(node);
  const descriptorSummary = linkedEntry?.descriptorSummary ?? {};
  return {
    nodeId: node.id,
    nodeLabel: node.displayName || node.id,
    nodeCategory: node.category || "utility",
    currentModuleName: resolveCurrentModuleName(node),
    currentModuleResourceId: node.resources?.[0]?.resourceId || node.resources?.[0]?.id || "",
    currentModuleVersion: typeof descriptorSummary.version === "string" ? descriptorSummary.version : "",
    currentParams: { ...node.params },
    existingCustomEffectId: linkedEntry?.id,
    existingCustomEffectName: linkedEntry?.name,
    descriptorSummary: { ...descriptorSummary },
  };
}

function buildNodeContextKey(node: GraphNode): string {
  return JSON.stringify(buildNodeContext(node));
}

async function designerApiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const apiBase = getApiBaseUrl().trim().replace(/\/+$/, "");
  if (!apiBase) {
    throw new Error(tr("customEffects.toneSharingApiBaseUrl"));
  }

  const headers = new Headers(init.headers ?? {});
  headers.set("accept", "application/json");
  if (init.body && !headers.has("content-type")) {
    headers.set("content-type", "application/json");
  }

  // The AI routes need the signed-in session. The cookie never reaches the API from the app's
  // own origin, so the session goes as a header, which toneSharingFetch adds for the API's origin.
  const response = await toneSharingFetch(`${apiBase}${path}`, { ...init, headers });

  let payload: { ok?: boolean; data?: T; error?: { message?: string } } | null = null;
  try {
    payload = (await response.json()) as { ok?: boolean; data?: T; error?: { message?: string } };
  } catch {
    payload = null;
  }

  if (!response.ok || !payload?.ok) {
    throw new Error(payload?.error?.message ?? tr("common.requestFailed", { status: response.status }));
  }

  return payload.data as T;
}

function latestRevision(): DesignerRevisionDetail | null {
  return state.response?.latestRevision ?? null;
}

function getPendingPrompt(): string {
  return normaliseText(inputElement?.value ?? "", 480);
}

function slugifyFileStem(value: string): string {
  const slug = value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64);
  return slug || "custom-effect";
}

function formatParamRows(parameters: Record<string, number>): string {
  const entries = Object.entries(parameters);
  if (entries.length === 0) {
    return '<div class="custom-effect-designer-empty">' + trHtml("customEffects.noParametersInThisPlan") + '</div>';
  }
  return entries
    .map(([key, value]) => `
      <div class="custom-effect-designer-param-row">
        <span>${escapeHtml(key)}</span>
        <strong>${Number.isFinite(value) ? value.toFixed(2) : "0.00"}</strong>
      </div>
    `)
    .join("");
}

function renderThread(messages: DesignerMessage[]): void {
  if (!threadElement) {
    return;
  }
  threadElement.innerHTML = messages.length > 0
    ? messages
        .map((message) => `
          <div class="custom-effect-designer-bubble ${message.role === "user" ? "is-user" : "is-assistant"}">
            <div class="custom-effect-designer-bubble-role">${message.role === "user" ? trHtml("customEffects.you") : trHtml("customEffects.designer")}</div>
            <div class="custom-effect-designer-bubble-text">${escapeHtml(message.content)}</div>
          </div>
        `)
        .join("")
    : '<div class="custom-effect-designer-empty">' + trHtml("customEffects.startByDescribingTheEffect") + '</div>';
  threadElement.scrollTop = threadElement.scrollHeight;
}

function renderPlan(plan: ModuleDesignPlan | null): void {
  if (!planElement) {
    return;
  }
  if (!plan) {
    planElement.innerHTML = '<div class="custom-effect-designer-empty">' + trHtml("customEffects.describeTheSoundYouWant") + '</div>';
    return;
  }

  const tags = plan.tags.length > 0
    ? `<div class="custom-effect-designer-tags">${plan.tags.map((tag) => `<span class="custom-effect-designer-tag">${escapeHtml(tag)}</span>`).join("")}</div>`
    : "";
  const highlights = plan.designHighlights.length > 0
    ? `<div class="custom-effect-designer-limitations">${plan.designHighlights.map((item) => `<p>${escapeHtml(item)}</p>`).join("")}</div>`
    : "";
  const limitations = plan.limitations.length > 0
    ? `<div class="custom-effect-designer-limitations">${plan.limitations.map((item) => `<p>${escapeHtml(item)}</p>`).join("")}</div>`
    : "";
  const readinessLabel = plan.executionReadiness === "plan_only" ? tr("customEffects.designBrief") : tr("customEffects.executable");

  planElement.innerHTML = `
    <div class="custom-effect-designer-plan-header">
      <strong>${escapeHtml(plan.title)}</strong>
      <span class="custom-effect-designer-badge">${escapeHtml(plan.category)} · ${readinessLabel}</span>
    </div>
    <p class="custom-effect-designer-plan-summary">${escapeHtml(plan.summary)}</p>
    <div class="custom-effect-designer-param-grid">${formatParamRows(plan.parameters)}</div>
    ${tags}
    ${highlights}
    ${limitations}
  `;
}

function renderRevision(revision: DesignerRevisionDetail | null): void {
  if (!revisionElement) {
    return;
  }
  if (!revision) {
    revisionElement.innerHTML = '<div class="custom-effect-designer-empty">' + trHtml("customEffects.generateAModuleToCreate") + '</div>';
    return;
  }

  const manifest = revision.manifest ?? {};
  const validation = typeof manifest.validation === "object" && manifest.validation !== null
    ? manifest.validation as Record<string, unknown>
    : {};
  const descriptorSummary = typeof manifest.descriptorSummary === "object" && manifest.descriptorSummary !== null
    ? manifest.descriptorSummary as Record<string, unknown>
    : {};
  const fileName = typeof manifest.fileName === "string" ? manifest.fileName : `${revision.title}.wasm`;
  const byteLength = typeof validation.byteLength === "number" ? validation.byteLength : 0;
  const version = typeof descriptorSummary.version === "string" ? descriptorSummary.version : "";
  const specText = normaliseText(revision.specText, 12_000);
  const descriptorText = normaliseText(revision.descriptorText, 12_000);
  const specBlock = specText
    ? `<div class="custom-effect-designer-limitations"><strong>${trHtml("customEffects.implementationSpec")}</strong><pre>${escapeHtml(specText)}</pre></div>`
    : "";
  const descriptorBlock = descriptorText
    ? `<div class="custom-effect-designer-limitations"><strong>${trHtml("customEffects.descriptor")}</strong><pre>${escapeHtml(descriptorText)}</pre></div>`
    : "";

  revisionElement.innerHTML = `
    <div class="custom-effect-designer-plan-header">
      <strong>${escapeHtml(revision.title)}</strong>
      <span class="custom-effect-designer-badge">${escapeHtml(revision.category)}</span>
    </div>
    <p class="custom-effect-designer-plan-summary">${escapeHtml(revision.summary)}</p>
    <div class="custom-effect-designer-revision-meta">
      <div><span>${trHtml("common.file2")}</span><strong>${escapeHtml(fileName)}</strong></div>
      <div><span>${trHtml("common.size")}</span><strong>${trHtml("customEffects.bytes", { byteLength: byteLength.toLocaleString() })}</strong></div>
      <div><span>${trHtml("customEffects.revision")}</span><strong>${escapeHtml(revision.id)}</strong></div>
      ${version ? `<div><span>${trHtml("customEffects.version")}</span><strong>${escapeHtml(version)}</strong></div>` : ""}
    </div>
    <div class="custom-effect-designer-param-grid">${formatParamRows(revision.plan.parameters)}</div>
    ${specBlock}
    ${descriptorBlock}
  `;
}

function renderDesigner(): void {
  if (!modal) {
    return;
  }

  const response = state.response;
  const plan = response?.session.currentPlan ?? null;
  const revision = latestRevision();

  subtitleElement!.textContent = state.node
    ? `${state.node.displayName || state.node.id} · ${resolveCurrentModuleName(state.node)}`
    : tr("effects.describeTheCustomEffectYou");
  statusElement!.textContent = state.statusMessage || (response ? tr("customEffects.session", { session: response.session.id }) : "");
  footerNoteElement!.textContent = plan?.limitations[0] ?? tr("customEffects.generatedModulesStayLocalUntil");

  renderThread(response?.session.messages ?? []);
  renderPlan(plan);
  renderRevision(revision);
  syncDesignerButtons();
}

function syncDesignerButtons(): void {
  const response = state.response;
  const plan = response?.session.currentPlan ?? null;
  const revision = latestRevision();
  const pendingPrompt = getPendingPrompt();
  const canGenerate = Boolean(response) && (Boolean(pendingPrompt) || (plan?.executionReadiness !== "plan_only" && Boolean(plan)));
  const hasRevision = Boolean(revision);
  if (inputElement) {
    inputElement.disabled = state.busy;
  }
  if (sendButton) {
    sendButton.disabled = state.busy || !response;
  }
  if (generateButton) {
    generateButton.disabled = state.busy || !canGenerate;
    if (pendingPrompt) {
      generateButton.textContent = plan ? tr("customEffects.generateFromPrompt") : tr("customEffects.designGenerate");
    } else {
      generateButton.textContent = plan?.executionReadiness === "plan_only" ? tr("customEffects.planOnly") : tr("common.generateModule");
    }
  }
  if (downloadButton) {
    downloadButton.disabled = state.busy || !hasRevision;
  }
  if (saveButton) {
    saveButton.disabled = state.busy || !hasRevision;
  }
  if (applyButton) {
    applyButton.disabled = state.busy || !hasRevision;
  }
}

function setBusy(busy: boolean, statusMessage = ""): void {
  state.busy = busy;
  state.statusMessage = statusMessage;
  renderDesigner();
}

let designerOpenToken = 0;

function closeDesigner(): void {
  designerOpenToken++;
  if (!modal) {
    return;
  }
  modal.style.display = "none";
}

async function createSessionForNode(node: GraphNode, token: number): Promise<void> {
  const response = await designerApiFetch<DesignerSessionResponse>("/module-sessions", {
    method: "POST",
    body: JSON.stringify({
      nodeContext: buildNodeContext(node),
    }),
  });
  sessionCacheByNodeId.set(node.id, {
    contextKey: buildNodeContextKey(node),
    response,
  });
  if (token !== designerOpenToken || state.node !== node) {
    return;
  }
  state.response = response;
}

async function submitPrompt(content: string, options: { clearInput?: boolean; token?: number } = {}): Promise<DesignerSessionResponse | null> {
  const sessionId = state.response?.session.id ?? "";
  const activeNode = state.node;
  const token = options.token ?? designerOpenToken;
  if (!content || !sessionId || !activeNode) {
    if (!content) {
      showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.enterAPromptFirst"));
    }
    return null;
  }

  const response = await designerApiFetch<DesignerSessionResponse>(`/module-sessions/${encodeURIComponent(sessionId)}/messages`, {
    method: "POST",
    body: JSON.stringify({ content }),
  });
  sessionCacheByNodeId.set(activeNode.id, {
    contextKey: buildNodeContextKey(activeNode),
    response,
  });
  if (token !== designerOpenToken || state.node !== activeNode) {
    return null;
  }
  state.response = response;
  if (options.clearInput !== false && inputElement) {
    inputElement.value = "";
  }
  return response;
}

async function sendPrompt(): Promise<void> {
  const content = getPendingPrompt();
  const token = designerOpenToken;

  try {
    setBusy(true, tr("customEffects.updatingDesign"));
    await submitPrompt(content, { token });
  } catch (error) {
    if (token === designerOpenToken) {
      showNotification(tr("customEffects.customEffectDesigner"), describeError(error));
    }
  } finally {
    if (token === designerOpenToken) {
      setBusy(false);
      inputElement?.focus();
    }
  }
}

async function generateRevision(): Promise<void> {
  const sessionId = state.response?.session.id ?? "";
  const activeNode = state.node;
  const token = designerOpenToken;
  if (!sessionId || !activeNode) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.openADesignerSessionFirst"));
    return;
  }

  try {
    const pendingPrompt = getPendingPrompt();
    setBusy(true, pendingPrompt ? tr("customEffects.designingAndGenerating") : tr("customEffects.generatingModule"));
    if (pendingPrompt) {
      const updated = await submitPrompt(pendingPrompt, { token });
      if (!updated || token !== designerOpenToken) {
        return;
      }
    }

    const plan = state.response?.session.currentPlan ?? null;
    if (!plan) {
      showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.describeTheEffectYouWant"));
      return;
    }
    if (plan.executionReadiness === "plan_only") {
      showNotification(tr("customEffects.customEffectDesigner"), plan.limitations[0] ?? tr("customEffects.thisDesignIsNotExecutable"));
      return;
    }

    const response = await designerApiFetch<DesignerSessionResponse>(`/module-sessions/${encodeURIComponent(sessionId)}/generate`, {
      method: "POST",
      body: JSON.stringify({}),
    });
    sessionCacheByNodeId.set(activeNode.id, {
      contextKey: buildNodeContextKey(activeNode),
      response,
    });
    if (token !== designerOpenToken || state.node !== activeNode) {
      return;
    }
    state.response = response;
  } catch (error) {
    if (token === designerOpenToken) {
      showNotification(tr("customEffects.customEffectDesigner"), describeError(error));
    }
  } finally {
    if (token === designerOpenToken) {
      setBusy(false);
    }
  }
}

async function downloadLatestRevision(): Promise<void> {
  const revision = latestRevision();
  if (!revision) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.generateARevisionFirst"));
    return;
  }

  const zipLib = window.JSZip;
  if (!zipLib) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.archiveLibraryIsNotAvailable"));
    return;
  }

  try {
    setBusy(true, tr("customEffects.preparingBundleDownload"));
    const manifest = revision.manifest ?? {};
    const zip = new zipLib();
    const folderName = `${slugifyFileStem(revision.title)}-${revision.id}`;
    const fileName = typeof manifest.fileName === "string" && manifest.fileName.trim()
      ? manifest.fileName.trim()
      : "module.wasm";

    zip.file(`${folderName}/${fileName}`, revision.moduleBase64, { base64: true });
    zip.file(`${folderName}/manifest.json`, JSON.stringify(manifest, null, 2));
    zip.file(`${folderName}/revision.json`, JSON.stringify({
      id: revision.id,
      title: revision.title,
      summary: revision.summary,
      category: revision.category,
      createdAt: revision.createdAt,
      plan: revision.plan,
    }, null, 2));
    if (revision.descriptorText.trim()) {
      zip.file(`${folderName}/descriptor.txt`, revision.descriptorText);
    }
    if (revision.specText.trim()) {
      zip.file(`${folderName}/spec.txt`, revision.specText);
    }

    const validation = manifest.validation;
    if (validation && typeof validation === "object") {
      zip.file(`${folderName}/validation-report.json`, JSON.stringify(validation, null, 2));
    }

    const blob = await zip.generateAsync({ type: "blob" });
    postMessage({
      type: "exportGeneratedCustomEffectBundle",
      fileName: `${folderName}.custom-effect.zip`,
      data: arrayBufferToBase64(await blob.arrayBuffer()),
    });
  } catch (error) {
    showNotification(tr("customEffects.customEffectDesigner"), describeError(error));
  } finally {
    setBusy(false);
  }
}

function importLatestRevision(applyToNode: boolean): void {
  const node = state.node;
  const response = state.response;
  const revision = latestRevision();
  if (!node || !response || !revision) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.generateARevisionFirst"));
    return;
  }

  const linkedEntry = currentNodeLinkedEntry(node);
  const manifest = revision.manifest ?? {};
  const descriptorSummary = typeof manifest.descriptorSummary === "object" && manifest.descriptorSummary !== null
    ? manifest.descriptorSummary as Record<string, unknown>
    : {};
  const generationBackend = typeof manifest.generationBackend === "object" && manifest.generationBackend !== null
    ? manifest.generationBackend as Record<string, unknown>
    : {};
  const fileName = typeof manifest.fileName === "string" ? manifest.fileName : `${revision.title}.wasm`;
  const generationBackendType = typeof generationBackend.type === "string" ? generationBackend.type : "";
  const baseEntryId = linkedEntry?.id || revision.title.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "") || "custom-effect";
  const moduleResourceId = `custom-effect:${baseEntryId}:${revision.id}`;

  importGeneratedCustomEffect(node.id, {
    ...(linkedEntry?.id ? { id: linkedEntry.id } : {}),
    name: revision.title,
    category: revision.category,
    description: revision.summary,
    origin: "generated",
    latestRevisionId: revision.id,
    tags: revision.plan.tags,
    defaultParams: revision.plan.parameters,
    descriptorSummary,
    moduleData: revision.moduleBase64,
    moduleFileName: fileName,
    moduleResourceId,
    moduleSubfolder: `custom-effects/generated/${response.session.id}/${revision.id}`,
    moduleMetadata: {
      customEffectRevisionId: revision.id,
      customEffectSessionId: response.session.id,
      ...(generationBackendType ? { customEffectGenerationBackend: generationBackendType } : {}),
      customEffectSource: "module-generation-api",
    },
    descriptorText: revision.descriptorText,
    specText: revision.specText,
    manifest,
    sessionId: response.session.id,
  }, applyToNode);

  sessionCacheByNodeId.delete(node.id);

  showNotification(applyToNode ? tr("customEffects.applyingGeneratedCustomEffect") : tr("customEffects.savingGeneratedCustomEffect"), revision.title);
}

export async function openCustomEffectDesigner(node: GraphNode): Promise<void> {
  if (!isFeatureEnabled(Features.CustomEffects)) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.customEffectsAreDisabledIn"));
    return;
  }

  if (!modal) {
    showNotification(tr("customEffects.customEffectDesigner"), tr("customEffects.designerUiIsUnavailable"));
    return;
  }

  const token = ++designerOpenToken;
  state.node = node;
  modal.style.display = "flex";

  const cached = sessionCacheByNodeId.get(node.id);
  const contextKey = buildNodeContextKey(node);
  if (cached && cached.contextKey === contextKey) {
    state.response = cached.response;
    state.busy = false;
    state.statusMessage = "";
    renderDesigner();
    inputElement?.focus();
    return;
  }
  if (cached) {
    sessionCacheByNodeId.delete(node.id);
  }

  try {
    state.response = null;
    setBusy(true, tr("customEffects.openingDesigner"));
    await createSessionForNode(node, token);
  } catch (error) {
    if (token === designerOpenToken) {
      showNotification(tr("customEffects.customEffectDesigner"), describeError(error));
    }
  } finally {
    if (token === designerOpenToken) {
      setBusy(false);
      inputElement?.focus();
    }
  }
}

export function initializeCustomEffectDesignerModal(): void {
  if (!modal) {
    return;
  }

  const closeButton = document.getElementById("custom-effect-designer-close") as HTMLButtonElement | null;
  closeButton?.addEventListener("click", closeDesigner);
  modal.addEventListener("mousedown", (event) => {
    if (event.target === modal) {
      closeDesigner();
    }
  });

  sendButton?.addEventListener("click", () => {
    void sendPrompt();
  });
  generateButton?.addEventListener("click", () => {
    void generateRevision();
  });
  downloadButton?.addEventListener("click", () => {
    void downloadLatestRevision();
  });
  saveButton?.addEventListener("click", () => {
    importLatestRevision(false);
  });
  applyButton?.addEventListener("click", () => {
    importLatestRevision(true);
  });
  inputElement?.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void sendPrompt();
    }
  });
  inputElement?.addEventListener("input", () => {
    syncDesignerButtons();
  });

  renderDesigner();
}