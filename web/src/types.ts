export type Right = 'control.access' | 'control.press' | 'control.rundown' | 'control.players' | 'control.listen' | 'control.buttons' | 'control.pages' | 'control.panels' | 'control.remove';
export interface Me {
  user: { name: string; display: string; admin: boolean };
  rights: Right[];
  version: string;
  cockpit: string | null;
}
export type Args = Record<string, string | number>;
export interface Step {
  cmd: string;
  args: Args;
  label: string;
}
export type Trigger = 'press' | 'hold' | 'confirm';
export interface Btn {
  id: string;
  at: number;
  icon: string;
  name: string;
  steps: Step[];
  /** Ce qu'il affiche ; aucun : d'après ses actions ; sans commande : rien. */
  tell: Step | null;
  trigger: Trigger;
}
export interface Page {
  id: string;
  name: string;
  buttons: Btn[];
}
export interface Panel {
  id: string;
  name: string;
  room: string;
  pages: Page[];
  players: string[];
  listen: string[];
}
export interface Tell {
  text: string;
  tone?: 'air' | 'ok' | 'next' | 'warn';
  until?: number;
  secs?: number;
}
export interface Player {
  id: string;
  name: string;
  state: string;
  clip: string;
  total: number;
  left: number;
  until: number | null;
  error: string;
}
export interface Input {
  id: string;
  source: string;
  name: string;
  video: boolean;
  audio: boolean;
}
export interface Show {
  id: string;
  name: string;
  room: string;
  start: number;
  air: boolean;
}
export interface Item {
  id: string;
  n: string;
  title: string;
  secs: number;
  video: boolean;
}
export interface Rundown {
  id: string;
  name: string;
  room: string;
  start: number;
  end: number;
  air: { story: string; since: number } | null;
  items: Item[];
  team: { name: string; role: string }[];
}
export interface Wall {
  panels: { id: string; name: string }[];
  panel: Panel;
  tells: Record<string, Tell>;
  running: string[];
  players: Record<string, Player>;
  airDown: boolean;
  inputs: Input[];
  newsroom: boolean;
  chosen: boolean;
  shows: Show[];
  rundown: Rundown | null;
  zone: string | null;
}
export interface Choice {
  v: string;
  l: string;
  of?: string;
}
export interface Param {
  id: string;
  name: string;
  kind: 'pick' | 'text' | 'number';
  empty?: string | null;
  options?: Choice[];
  min?: number;
  max?: number;
  unit?: string;
  start?: number;
}
export interface Command {
  id: string;
  name: string;
  params: Param[];
  tells: boolean;
}
export interface Catalog {
  apps: { id: string; name: string; commands: Command[] }[];
  own: Command[];
  players: Choice[];
}
