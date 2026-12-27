// Une régie : son nom, le conducteur qu'elle suit, ses vidéos, ce qu'on y écoute.
import { useEffect, useState, type ReactNode } from 'react';
import { Dropdown, Modal, Switch } from '@strata/ui';
import { api, report } from './api';
import type { Catalog, Panel, Wall } from './types';

export const Field = ({ t, children }: { t: string; children: ReactNode }) => <div className="fl"><span>{t}</span>{children}</div>;

export function Setup({ w, v, onClose, onMade }: { w: Wall; v: Panel | null; onClose: () => void; onMade: (id: string) => void }) {
  const [p, set] = useState({ name: v?.name ?? '', room: v?.room ?? '', players: v?.players ?? [], listen: v?.listen ?? [] });
  const [c, setC] = useState<Catalog | null>(null);
  useEffect(() => void api<Catalog>('GET', '/api/catalog').then(setC, report), []);
  const rooms = [...new Set([...w.shows.map((x) => x.room), p.room])].filter(Boolean);
  const heard = w.inputs.filter((i) => i.audio);
  const known = c?.players ?? [];
  const players = [...known, ...p.players.filter((x) => !known.some((k) => k.v === x)).map((x) => ({ v: x, l: `Player ${x}` }))];
  const flip = (l: string[], x: string, on: boolean) => (on ? [...l, x] : l.filter((y) => y !== x));
  const save = async () => {
    if (!p.name.trim()) return;
    // Tout coché : tout, y compris ce qui viendra.
    const listen = heard.every((i) => p.listen.includes(i.id)) ? [] : p.listen;
    try {
      const r = await api<{ id: string } | undefined>(v ? 'PUT' : 'POST', v ? `/api/panels/${v.id}` : '/api/panels', { ...p, listen });
      if (r) onMade(r.id);
      onClose();
    } catch (e) {
      report(e);
    }
  };
  return (
    <Modal title={v ? 'Réglages de la régie' : 'Nouvelle régie'} onClose={onClose} onSubmit={() => void save()} footer={<><span className="sp" /><button type="button" className="btn" onClick={onClose}>Annuler</button><button type="button" className="btn pri" disabled={!p.name.trim()} onClick={() => void save()}>{v ? 'Enregistrer' : 'Créer'}</button></>}>
      <div className="mdl">
        <Field t="Nom"><input className="inp" autoFocus maxLength={60} placeholder="Régie A" value={p.name} onChange={(e) => set({ ...p, name: e.target.value })} /></Field>
        {(w.newsroom || p.room) && <Field t="Conducteur de Newsroom"><Dropdown value={p.room} options={[{ value: '', label: 'Toutes les régies' }, ...rooms.map((r) => ({ value: r, label: r }))]} onChange={(room) => set({ ...p, room })} /></Field>}
        {!!players.length && <Field t="Vidéos (quatre au plus)"><div className="sws">{players.map((x) => <Switch key={x.v} label={x.l} checked={p.players.includes(x.v)} disabled={!p.players.includes(x.v) && p.players.length > 3} onChange={(on) => set({ ...p, players: flip(p.players, x.v, on) })} />)}</div></Field>}
        {!!heard.length && <Field t="Écoute"><div className="sws">{heard.map((i) => <Switch key={i.id} label={i.name} checked={!p.listen.length || p.listen.includes(i.id)} onChange={(on) => set({ ...p, listen: flip(p.listen.length ? p.listen : heard.map((x) => x.id), i.id, on) })} />)}</div></Field>}
      </div>
    </Modal>
  );
}
