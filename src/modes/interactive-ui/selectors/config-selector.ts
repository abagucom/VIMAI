import { Container, type Focusable, Spacer } from "@earendil-works/vimai-tui";
import type { ResolvedPaths } from "../../../plugins-resource-themes/resource-loader-types.js";
import type { SettingsManager } from "../../../system-settings/settings-manager.js";
import { buildGroups } from "../../../interactive-ui/selectors-more/config-selector-data.js";
import { ConfigSelectorHeader, ResourceList } from "../../../interactive-ui/selectors-more/config-selector-list.js";
import { DynamicBorder } from "../../../interactive-renderers-border/dynamic-border.js";

export { buildGroups, type FlatEntry, type ResourceGroup, type ResourceItem, type ResourceSubgroup, type ResourceType } from "../../../interactive-ui/selectors-more/config-selector-data.js";
export { ConfigSelectorHeader, ResourceList } from "../../../interactive-ui/selectors-more/config-selector-list.js";

export class ConfigSelectorComponent extends Container implements Focusable {
	private resourceList: ResourceList;

	private _focused = false;
	get focused(): boolean {
		return this._focused;
	}
	set focused(value: boolean) {
		this._focused = value;
		this.resourceList.focused = value;
	}

	constructor(
		resolvedPaths: ResolvedPaths,
		settingsManager: SettingsManager,
		cwd: string,
		agentDir: string,
		onClose: () => void,
		onExit: () => void,
		requestRender: () => void,
		terminalHeight?: number,
	) {
		super();

		const groups = buildGroups(resolvedPaths);

		this.addChild(new Spacer(1));
		this.addChild(new DynamicBorder());
		this.addChild(new Spacer(1));
		this.addChild(new ConfigSelectorHeader());
		this.addChild(new Spacer(1));

		this.resourceList = new ResourceList(groups, settingsManager, cwd, agentDir, terminalHeight);
		this.resourceList.onCancel = onClose;
		this.resourceList.onExit = onExit;
		this.resourceList.onToggle = () => requestRender();
		this.addChild(this.resourceList);

		this.addChild(new Spacer(1));
		this.addChild(new DynamicBorder());
	}

	getResourceList(): ResourceList {
		return this.resourceList;
	}
}
