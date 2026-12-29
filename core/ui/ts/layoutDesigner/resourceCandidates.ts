/** The model and IR selectors an effect can have on a layout. */

import { tr } from "../i18n.js";
import type { LayoutResourceCandidate } from "./types.js";

interface ResourceUsingEffect {
  requiresResource?: boolean;
  resourceType?: string;
  exposedResources?: Array<{ resourceId: string; displayName: string; resourceType: string; resourceIndex?: number; allowBrowseFile?: boolean }>;
}

export function resourceCandidates(effect?: ResourceUsingEffect): LayoutResourceCandidate[] {
  const exposed = effect?.exposedResources ?? [];
  if (exposed.length > 0) {
    return exposed.map((resource, index) => {
      const resourceIndex = resource.resourceIndex ?? index;
      return {
        controlKey: `__resource__:${resource.resourceId}:${resourceIndex}`,
        displayName: resource.displayName || resource.resourceId,
        resourceType: resource.resourceType,
        resourceIndex,
        exposedResourceId: resource.resourceId,
        allowBrowseFile: resource.allowBrowseFile ?? true,
      };
    });
  }
  if (!effect?.requiresResource || !effect.resourceType) return [];
  const { resourceType } = effect;
  return [{
    controlKey: "__resource__:primary:0",
    displayName: resourceType === "nam" ? tr("common.model") : resourceType === "ir" ? tr("common.ir") : tr("common.resource"),
    resourceType,
    resourceIndex: 0,
    allowBrowseFile: true,
  }];
}
