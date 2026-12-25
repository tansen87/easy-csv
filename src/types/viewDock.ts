/**
 * Right-hand dock identities (design 076).
 *
 * The id lives here rather than next to the panel registry so `components/`
 * can name a panel without importing business code (019 §5.2 forbids that).
 */

export type ViewPanelId = "profile" | "version" | "variables" | "ai";
