// Le client de l'API : JSON, erreurs en français. Le Core relaie Control et ajoute l'identité ; une session
// expirée (401) recharge la page, que le Core envoie à la connexion.
import { toast } from '@strata/ui';
import type { Wall } from './types';
import { setClock } from './util';

export async function api<T = unknown>(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  let res: Response;
  try {
    res = await fetch(path, { method, signal, credentials: 'same-origin', headers: body === undefined ? {} : { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
  } catch {
    throw new Error('the server does not answer');
  }
  if (res.status === 401) location.reload();
  const text = await res.text();
  if (!res.ok) throw new Error(text || res.statusText);
  return (text ? JSON.parse(text) : undefined) as T;
}

/** Attend chaque changement d'une régie ; rend de quoi arrêter. */
export function follow(panel: string, on: (s: Wall) => void, up: (ok: boolean) => void): () => void {
  const stop = new AbortController();
  let v = 0;
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
  void (async () => {
    while (!stop.signal.aborted) {
      const cut = new AbortController();
      const end = () => cut.abort();
      const late = setTimeout(end, 30000);
      stop.signal.addEventListener('abort', end);
      try {
        const r = await api<{ v: number; now: number; state: Wall | null }>('GET', `/api/state?panel=${encodeURIComponent(panel)}&v=${v}`, undefined, cut.signal);
        if (stop.signal.aborted) return;
        v = r.v;
        setClock(r.now, r.state?.zone);
        if (r.state) on(r.state);
        up(true);
      } catch {
        if (stop.signal.aborted) return;
        up(false);
        await wait(1500);
      } finally {
        clearTimeout(late);
        stop.signal.removeEventListener('abort', end);
      }
    }
  })();
  return () => stop.abort();
}

const FR: Record<string, string> = {
  'the server does not answer': 'Le serveur ne répond pas',
  'you are not allowed to do this': 'Pas permis',
  'a name is needed': 'Nom à donner',
  'this is no longer here': 'Supprimé entre-temps',
  'this place is taken': 'Cette place est prise',
  'this button cannot be kept': 'Bouton refusé',
  'this button is already running': 'Déjà en cours',
  'this action does not exist': 'Cette action n’existe plus',
  'this action is not complete': 'Action incomplète',
  'this is too many': 'Trop de régies ou de pages',
  'a panel keeps one page': 'Une régie garde au moins une page',
  'no guest is waiting': 'Aucun invité en attente',
  'no rundown to follow': 'Aucun conducteur à suivre',
  'this device is unknown': 'Appareil introuvable sur le réseau',
  'the settings cannot be written': 'Réglages non enregistrés',
};

Object.assign(FR, {
  'this channel is a recorder': 'c’est un recorder',
  'this item is on air': 'déjà à l’antenne',
  'on air': 'déjà à l’antenne',
  'nothing is loaded': 'rien n’est chargé',
  'stop the channel first': 'à arrêter d’abord',
  'no story to put on air': 'aucun sujet à lancer',
});

export const said = (m: string) =>
  m.startsWith('{"guard"') ? 'le serveur est trop chargé pour enregistrer' : FR[m] ?? m.replace(/^(?:this channel is controlled by|in the hands of) (.+)$/, 'commandé par $1')
    .replace(/^this (station|computer) .*(prepare|control|access|station).*$/, 'ce poste n’a pas la main sur l’antenne')
    .replace(/^.*(missing right|not allowed|do not have the right|no access|forbidden|not open to this person|no such person|administrators).*$/i, 'pas permis');
const up = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
export const report = (e: unknown) => void toast(up(said((e as Error)?.message ?? String(e))), 'error');
