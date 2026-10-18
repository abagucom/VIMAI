import { type Static, Type } from "typebox";
import { Compile } from "typebox/compile";

export const ColorValueSchema = Type.Union([
	Type.String(),
	Type.Number({ minimum: 0, maximum: 255 }),
	Type.Array(Type.Union([Type.String(), Type.Number({ minimum: 0, maximum: 255 })])),
]);

export type ColorValue = Static<typeof ColorValueSchema>;

export const ThemeJsonSchema = Type.Object({
	name: Type.String(),
	colors: Type.Object({
		fg: ColorValueSchema,
		bg: ColorValueSchema,
		border: ColorValueSchema,
		muted: ColorValueSchema,
		accent: ColorValueSchema,
		error: ColorValueSchema,
		warning: ColorValueSchema,
		success: ColorValueSchema,
		info: ColorValueSchema,
		userMsg: ColorValueSchema,
		userMsgBg: ColorValueSchema,
		agentMsg: ColorValueSchema,
		agentMsgBg: ColorValueSchema,
		toolMsg: ColorValueSchema,
		toolMsgBg: ColorValueSchema,
		toolTitle: ColorValueSchema,
		thinking: ColorValueSchema,
		custom: Type.Optional(Type.Record(Type.String(), ColorValueSchema)),
	}),
	syntax: Type.Optional(
		Type.Record(
			Type.String(),
			Type.Union([
				ColorValueSchema,
				Type.Object({
					fg: ColorValueSchema,
					bold: Type.Optional(Type.Boolean()),
					italic: Type.Optional(Type.Boolean()),
				}),
			]),
		),
	),
	vars: Type.Optional(Type.Record(Type.String(), ColorValueSchema)),
	export: Type.Optional(
		Type.Object({
			pageBg: Type.Optional(ColorValueSchema),
			cardBg: Type.Optional(ColorValueSchema),
			infoBg: Type.Optional(ColorValueSchema),
		}),
	),
});

export type ThemeJson = Static<typeof ThemeJsonSchema>;

export const validateThemeJson = Compile(ThemeJsonSchema);

export type ThemeColor =
	| "accent"
	| "border"
	| "borderAccent"
	| "borderMuted"
	| "success"
	| "error"
	| "warning"
	| "muted"
	| "dim"
	| "text"
	| "thinkingText"
	| "userMessageText"
	| "customMessageText"
	| "customMessageLabel"
	| "toolTitle"
	| "toolOutput"
	| "mdHeading"
	| "mdLink"
	| "mdLinkUrl"
	| "mdCode"
	| "mdCodeBlock"
	| "mdCodeBlockBorder"
	| "mdQuote"
	| "mdQuoteBorder"
	| "mdHr"
	| "mdListBullet"
	| "toolDiffAdded"
	| "toolDiffRemoved"
	| "toolDiffContext"
	| "syntaxComment"
	| "syntaxKeyword"
	| "syntaxFunction"
	| "syntaxVariable"
	| "syntaxString"
	| "syntaxNumber"
	| "syntaxType"
	| "syntaxOperator"
	| "syntaxPunctuation"
	| "thinkingOff"
	| "thinkingMinimal"
	| "thinkingLow"
	| "thinkingMedium"
	| "thinkingHigh"
	| "thinkingXhigh"
	| "bashMode";

export type ThemeBg =
	| "selectedBg"
	| "userMessageBg"
	| "customMessageBg"
	| "toolPendingBg"
	| "toolSuccessBg"
	| "toolErrorBg";

export type ColorMode = "truecolor" | "256color";

export interface ThemeInfo {
	name: string;
	path: string | undefined;
	isBuiltin: boolean;
}
