import { useCallback, useEffect, useRef, useState } from 'react';
import { StatusPill, TopBar, UserMenu, confirmDialog, nameTab, openContextMenu, type MenuEntry } from '@strata/ui';
import { ChevronDown, LayoutGrid, Pencil, Plus, Settings2, Trash2 } from 'lucide-react';
import { api, follow, report } from './api';
import { Edit } from './Edit';
import { connect } from './live';
import { Setup } from './Setup';
import { Touch } from './Touch';
import type { Me, Right, Wall } from './types';
import { hm, hms, useNow } from './util';

const Clock = () => <span className="clkb">{hms(useNow())}</span>;
const first = () => location.hash.slice(1) || localStorage.getItem('control.panel') || '';

export function App() {
  const [me, setMe] = useState<Me | null>(null);
  const [w, setW] = useState<Wall | null>(null);
  const [up, setUp] = useState(true);
  const [panel, setPanel] = useState(first);
  const [edit, setEdit] = useState(false);
  const [setup, setSetup] = useState<null | 'new' | 'edit'>(null);
  /** L'éditeur peut retenir (un bouton pas enregistré). */
  const hold = useRef<null | (() => Promise<boolean>)>(null);
  useEffect(() => {
    nameTab('strata-control');
    connect();
    api<Me>('GET', '/api/me').then(setMe, report);
    const back = () => setPanel(first());
    addEventListener('hashchange', back);
    return () => removeEventListener('hashchange', back);
  }, []);
  useEffect(() => follow(panel, setW, setUp), [panel]);
  const free = useCallback(async () => !hold.current || (await hold.current()), []);
  const go = async (id: string) => {
    if (!(await free())) return;
    localStorage.setItem('control.panel', id);
    history.replaceState(null, '', `#${id}`);
    setPanel(id);
  };
  const can = (r: Right) => !!me?.rights.includes(r);
  const drop = async () => {
    if (!w || !(await confirmDialog({ title: 'Supprimer cette régie ?', message: `${w.panel.name}, ses pages et ses boutons`, confirm: 'Supprimer', danger: true }))) return;
    hold.current = null;
    api('DELETE', `/api/panels/${w.panel.id}`).then(() => (setEdit(false), go('')), report);
  };
  const panels = (e: React.MouseEvent) => {
    const l: MenuEntry[] = w!.panels.map((p) => ({ label: p.name, icon: <LayoutGrid size={16} />, disabled: p.id === w!.panel.id, onClick: () => void go(p.id) }));
    if (can('control.panels')) l.push('sep', { label: 'Réglages de la régie', icon: <Settings2 size={16} />, onClick: () => setSetup('edit') }, { label: 'Nouvelle régie', icon: <Plus size={16} />, onClick: () => setSetup('new') });
    if (can('control.remove')) l.push('sep', { label: 'Supprimer la régie', icon: <Trash2 size={16} />, danger: true, onClick: () => void drop() });
    openContextMenu(e, l);
  };
  const shows = (e: React.MouseEvent) => {
    const pick = (show: string | null) => void api('POST', `/api/panels/${w!.panel.id}/follow`, { show }).catch(report);
    const t = (s: number) => `${Math.floor(s / 3600) % 24}:${String(Math.floor(s / 60) % 60).padStart(2, '0')}`;
    openContextMenu(e, [
      { label: 'D’après l’antenne et l’heure', disabled: !w!.chosen, onClick: () => pick(null) },
      'sep',
      ...w!.shows.map((x) => ({ label: `${t(x.start)}  ${x.name}`, side: x.room, disabled: w!.chosen && x.id === w!.rundown?.id, onClick: () => pick(x.id) })),
    ]);
  };
  const c = me?.cockpit;
  const has = !!w?.panel.id;
  const r = w?.rundown;
  const change = can('control.buttons') || can('control.pages');
  return (
    <div className="ex ctl">
      <TopBar
        module="Control"
        end={me && (
          <>
            {!up && <StatusPill connected={false} />}
            <Clock />
            {has && change && !edit && <button type="button" className="icoB" title="Modifier les boutons" aria-label="Modifier les boutons" onClick={() => setEdit(true)}><Pencil size={20} /></button>}
            {edit && <button type="button" className="btn pri" onClick={() => void free().then((ok) => ok && setEdit(false))}>Terminé</button>}
            <UserMenu name={me.user.display || me.user.name} role={me.user.admin ? 'Administrateur des serveurs' : undefined} onSignOut={() => (location.href = c ? `${c}?logout=1` : '/')} />
          </>
        )}
      >
        <div className="onair">
          {has && edit && <b>Modifier les boutons</b>}
          {has && !edit && r && (
            <>
              {r.air && <span className="pil air">Antenne</span>}
              {can('control.rundown') && w!.shows.length > 1 ? <button type="button" className="ttl" title="Choisir l’émission" onClick={shows}><b>{r.name}</b><ChevronDown size={18} /></button> : <b>{r.name}</b>}
              {!r.air && <span>{hm(r.start)}</span>}
            </>
          )}
          {has && <button type="button" className="ttl sub" title="Changer de régie" onClick={panels}>{w!.panel.name}<ChevronDown size={16} /></button>}
        </div>
      </TopBar>
      {me && w && (has ? edit ? <Edit w={w} can={can} hold={hold} /> : <Touch w={w} can={can} me={me} /> : (
        <main className="none">
          <div><LayoutGrid size={40} /><p>Aucune régie</p>{can('control.panels') && <button type="button" className="btn pri" onClick={() => setSetup('new')}><Plus size={18} />Créer une régie</button>}</div>
        </main>
      ))}
      {setup && w && <Setup w={w} v={setup === 'edit' ? w.panel : null} onClose={() => setSetup(null)} onMade={(id) => void go(id)} />}
    </div>
  );
}
