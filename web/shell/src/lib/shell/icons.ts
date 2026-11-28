/**
 * The shell icon registry. Nav entries and spaces name a Lucide icon (`NavEntry.icon`); only
 * names listed here render, anything else falls back to `box`. Add names as modules need them.
 */
import {
	Activity,
	AppWindow,
	AudioLines,
	Bell,
	Box,
	Captions,
	Clapperboard,
	Container,
	Cpu,
	Database,
	Download,
	Ellipsis,
	Film,
	Gauge,
	HardDrive,
	House,
	LayoutDashboard,
	Lock,
	LogOut,
	Music,
	Play,
	Search,
	Server,
	Settings,
	Share2,
	Tv,
	Workflow,
	Wrench,
	X
} from '@lucide/svelte';
import type { Component } from 'svelte';

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type IconComponent = Component<any>;

export const ICONS: Record<string, IconComponent> = {
	activity: Activity,
	'app-window': AppWindow,
	'audio-lines': AudioLines,
	bell: Bell,
	box: Box,
	captions: Captions,
	clapperboard: Clapperboard,
	container: Container,
	cpu: Cpu,
	database: Database,
	download: Download,
	ellipsis: Ellipsis,
	film: Film,
	gauge: Gauge,
	'hard-drive': HardDrive,
	house: House,
	'layout-dashboard': LayoutDashboard,
	lock: Lock,
	'log-out': LogOut,
	music: Music,
	play: Play,
	search: Search,
	server: Server,
	settings: Settings,
	'share-2': Share2,
	tv: Tv,
	workflow: Workflow,
	wrench: Wrench,
	x: X
};

export function iconFor(name: string | null | undefined): IconComponent {
	return (name && ICONS[name]) || Box;
}
