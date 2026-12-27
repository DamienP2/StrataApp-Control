// L'heure du serveur, dans son fuseau, et de petites choses.
import { useEffect, useState, type PointerEvent as Pointer } from 'react';

let off = 0;
let zone: string | undefined;

export function setClock(now: number, z?: string | null) {
  const d = now - Date.now();
  if (Math.abs(d - off) > 250) off = d;
  if (z) zone = z;
}
export const now = () => Date.now() + off;

const fmt = new Map<string, Intl.DateTimeFormat>();
const part = (k: string, o: Intl.DateTimeFormatOptions, ms: number) => {
  const key = `${k} ${zone}`;
  if (!fmt.has(key)) fmt.set(key, new Intl.DateTimeFormat('fr-FR', { ...o, timeZone: zone }));
  return fmt.get(key)!.format(ms);
};
export const hm = (ms: number) => part('hm', { hour: '2-digit', minute: '2-digit' }, ms);
export const hms = (ms: number) => part('hms', { hour: '2-digit', minute: '2-digit', second: '2-digit' }, ms);

const two = (n: number) => String(n).padStart(2, '0');
/** 3:12, 1:02:07 ; dépassé : +2:10. */
export const left = (ms: number) => {
  const s = Math.abs(ms > 0 ? Math.ceil(ms / 1000) : Math.floor(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  return `${ms < 0 ? '+' : ''}${h ? `${h}:` : ''}${h ? two(m) : m}:${two(s % 60)}`;
};

/** L'heure, à chaque seconde pile. */
const ears = new Set<(n: number) => void>();
let timer = 0;
const ring = () => {
  const t = now();
  ears.forEach((f) => f(t));
  timer = ears.size ? window.setTimeout(ring, 1000 - (now() % 1000) + 5) : 0;
};
export function useNow() {
  const [t, set] = useState(now);
  useEffect(() => {
    ears.add(set);
    if (!timer) timer = window.setTimeout(ring, 1000 - (now() % 1000) + 5);
    return () => void ears.delete(set);
  }, []);
  return t;
}

/** Un élément qu'on tire (souris ou doigt) vers un autre de la même famille : ses attributs `data-<kind>`. */
export function drag(kind: string, from: number, e: Pointer, drop: (to: number) => void) {
  if (e.button) return;
  const [x, y] = [e.clientX, e.clientY];
  const el = e.currentTarget as HTMLElement;
  const at = (v: PointerEvent) => document.elementFromPoint(v.clientX, v.clientY)?.closest<HTMLElement>(`[data-${kind}]`) ?? null;
  let on = false;
  let over: HTMLElement | null = null;
  const move = (v: PointerEvent) => {
    if (!on && Math.hypot(v.clientX - x, v.clientY - y) < 8) return;
    if (!on) {
      on = true;
      el.classList.add('held');
    }
    el.style.transform = `translate(${v.clientX - x}px, ${v.clientY - y}px)`;
    over?.classList.remove('over');
    over = at(v);
    over?.classList.add('over');
  };
  const end = (v: PointerEvent) => {
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', end);
    removeEventListener('pointercancel', end);
    el.classList.remove('held');
    el.style.transform = '';
    over?.classList.remove('over');
    if (!on) return;
    // Le clic qui suit n'en est pas un.
    const quiet = (c: Event) => c.stopPropagation();
    addEventListener('click', quiet, { capture: true, once: true });
    setTimeout(() => removeEventListener('click', quiet, true), 50);
    const to = v.type === 'pointerup' && over ? Number(over.dataset[kind]) : from;
    if (to !== from) drop(to);
  };
  addEventListener('pointermove', move);
  addEventListener('pointerup', end);
  addEventListener('pointercancel', end);
}
