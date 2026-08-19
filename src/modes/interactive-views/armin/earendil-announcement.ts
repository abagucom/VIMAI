import { Container, Spacer, Text } from "@earendil-works/vimai-tui";
import { theme } from "../../../interactive-theme-color/theme.js";
import { DynamicBorder } from "../../../interactive-renderers-border/dynamic-border.js";

const BLOG_URL = "https://mariozechner.at/posts/2026-04-08-ive-sold-out/";

export class EarendilAnnouncementComponent extends Container {
	constructor() {
		super();

		this.addChild(new DynamicBorder((text: string) => theme.fg("accent", text)));
		this.addChild(new Text(theme.bold(theme.fg("accent", "vimai has joined Earendil")), 1, 0));
		this.addChild(new Spacer(1));
		this.addChild(new Text(theme.fg("muted", "Read the blog post:"), 1, 0));
		this.addChild(new Text(theme.fg("mdLink", BLOG_URL), 1, 0));
		this.addChild(new Spacer(1));
		this.addChild(new Text(theme.fg("muted", "Press Enter or Esc to dismiss"), 1, 0));
	}
}
