// Mirrors modules/dashboard/src/model.rs and pf_core::wire::WidgetInfo. Replace with the
// ts-rs output in ./generated/ once `cargo xtask gen-types` writes it (decision D7).
export type WidgetSize = 'S' | 'M' | 'L' | 'XL';
export type Role = 'viewer' | 'admin';

export interface LayoutItem {
	widget_id: string;
	size: WidgetSize;
	config: unknown;
}

export interface LayoutResponse {
	items: LayoutItem[];
	is_default: boolean;
}

/** `WidgetInfo`: the spec is flattened next to `module`. */
export interface WidgetInfo {
	module: string;
	id: string;
	title: string;
	sizes: WidgetSize[];
	default_size: WidgetSize;
	topic: string | null;
	link: string | null;
	min_role: Role;
}

export interface WidgetList {
	items: WidgetInfo[];
	next_cursor: string | null;
}
