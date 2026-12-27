// Modifier les boutons : la grille, et à droite celui qu'on a touché.
import { useCallback, useEffect, useRef, useState, type MutableRefObject } from 'react';
import { Dropdown, Modal, Segmented, confirmDialog, openContextMenu, promptDialog, toast } from '@strata/ui';
import { AlarmClock, ArrowLeft, ArrowRight, Ellipsis, GripVertical, Pencil, Play, Plus, Podcast, Trash2, X } from 'lucide-react';
import { api, report } from './api';
import { ICONS, Logo, NAMES, appOf, guess, iconOf } from './icons';
import { Field } from './Setup';
import { HINT, missed, saidTell } from './Touch';
import type { Args, Btn, Catalog, Command, Page, Param, Right, Step, Trigger, Wall } from './types';
import { drag, useNow } from './util';

/** Comme le serveur : ces actions préparent ou finissent, le bouton dit plutôt ce que fait une autre. */
const MINOR = ['air.pause', 'air.stop', 'air.next', 'air.recStop', 'sound.stop', 'sound.fade', 'sound.level', 'graphics.out', 'graphics.next', 'call.mute', 'call.unmute', 'call.hang', 'restream.stop'];
const NONE: Step = { cmd: '', args: {}, label: '' };
const find = (c: Catalog | null, cmd: string) => [...(c?.apps.flatMap((a) => a.commands) ?? []), ...(c?.own ?? [])].find((x) => x.id === cmd);

/** Une action en toutes lettres : la commande et ses choix. */
function label(k: Command, a: Args) {
  const of = (p: Param) => {
    const v = a[p.id];
    if (v === undefined || v === '') return '';
    if (p.kind === 'pick') return p.options?.find((o) => o.v === v)?.l ?? '';
    return p.kind === 'number' ? (p.id === 'minutes' && !v ? '' : `${String(v).replace('.', ',').replace('-', '−')}${p.unit ? ` ${p.unit}` : ''}`) : String(v);
  };
  if (k.id === 'wait') return of(k.params[0]);
  if (k.id === 'osc') return `${a.address ?? ''} ${a.values ?? ''}`.trim();
  return [k.name, ...k.params.map(of)].filter(Boolean).join(' · ');
}

const Mark = ({ cmd }: { cmd: string }) => (cmd === 'wait' ? <span className="icb s"><AlarmClock size={17} /></span> : cmd === 'osc' ? <span className="icb s"><Podcast size={17} /></span> : <Logo app={appOf(cmd)} />);

/** Une action, ou ce qu'un bouton affiche (`only`). */
function Action({ c, v, only, onClose, onSave }: { c: Catalog; v: Step | null; only?: boolean; onClose: () => void; onSave: (s: Step) => void }) {
  const fits = (l: Command[]) => l.filter((k) => !only || k.tells);
  const apps = [...c.apps.map((a) => ({ ...a, commands: fits(a.commands) })), ...(only ? [] : c.own.map((k) => ({ id: k.id, name: k.name, commands: [k] })))].filter((a) => a.commands.length);
  const [cmd, setCmd] = useState(v?.cmd || '');
  const [args, setArgs] = useState<Args>(v?.args ?? {});
  const app = apps.find((a) => a.commands.some((k) => k.id === cmd));
  const k = app?.commands.find((x) => x.id === cmd);
  const start = (id: string) => {
    const n = apps.flatMap((a) => a.commands).find((x) => x.id === id)!;
    setCmd(id);
    // Les choix communs suivent ; un seul possible est pris.
    setArgs((old) => Object.fromEntries(n.params.flatMap((p) => {
      const o = p.options ?? [];
      const keep = p.kind === 'pick' && !o.some((x) => x.v === old[p.id]) ? undefined : old[p.id];
      const first = p.kind === 'number' ? p.start : o.length === 1 && !p.empty ? o[0].v : undefined;
      const one = keep || first;
      return one === undefined ? [] : [[p.id, one]];
    })));
  };
  /** Les choix d'un paramètre : ceux de son canal, quand ils en dépendent. */
  const options = (p: Param) => (p.options ?? []).filter((o) => o.of === undefined || Object.values(args).includes(o.of));
  const done = !!k && k.params.every((p) => p.empty || (args[p.id] !== undefined && args[p.id] !== '' && (p.kind !== 'pick' || options(p).some((o) => o.v === args[p.id]))));
  const save = () => done && onSave({ cmd: k!.id, args, label: label(k!, args) });
  const put = (p: Param, x: string | number) => setArgs((a) => {
    const n = { ...a, [p.id]: x };
    // Un autre canal : ce qu'on avait choisi dedans n'y est plus.
    for (const q of k!.params) if (q.options?.some((o) => o.of !== undefined) && !q.options.some((o) => o.v === n[q.id] && Object.values(n).includes(o.of!))) delete n[q.id];
    return n;
  });
  return (
    <Modal title={only ? 'Retour affiché' : v ? 'Modifier l’action' : 'Ajouter une action'} onClose={onClose} onSubmit={save} footer={<><span className="sp" /><button type="button" className="btn" onClick={onClose}>Annuler</button><button type="button" className="btn pri" disabled={!done} onClick={save}>{v || only ? 'Choisir' : 'Ajouter'}</button></>}>
      <div className="mdl">
        <div className="apg">{apps.map((a) => <button key={a.id} type="button" className={a === app ? 'on' : ''} onClick={() => start(a.commands[0].id)}><Mark cmd={a.id} /><span>{a.name}</span></button>)}</div>
        {app && app.commands.length > 1 && <Field t="Action"><Dropdown value={cmd} options={app.commands.map((x) => ({ value: x.id, label: x.name }))} onChange={start} /></Field>}
        {k?.params.map((p) => (
          <Field key={p.id} t={p.unit ? `${p.name} (${p.unit})` : p.name}>
            {p.kind === 'pick' ? (options(p).length || p.empty
              ? <Dropdown value={String(args[p.id] ?? '')} placeholder="Choisir" options={[...(p.empty ? [{ value: '', label: p.empty }] : []), ...options(p).map((o) => ({ value: o.v, label: o.l || 'Sans nom' }))]} onChange={(x) => put(p, x)} />
              : <small className="muted">{(p.options ?? []).length ? 'À choisir après' : `Rien à choisir dans ${app!.name}`}</small>)
              : p.kind === 'number'
                ? <Num key={cmd + p.id} v={Number(args[p.id] ?? p.start)} min={p.min!} max={p.max!} onChange={(x) => put(p, x)} />
                : <input className="inp" value={String(args[p.id] ?? '')} maxLength={200} placeholder={p.empty ?? ''} onChange={(e) => put(p, e.target.value)} />}
          </Field>
        ))}
      </div>
    </Modal>
  );
}

function Num({ v, min, max, onChange }: { v: number; min: number; max: number; onChange: (v: number) => void }) {
  const [t, set] = useState(String(v).replace('.', ','));
  const read = (s: string) => Math.min(max, Math.max(min, Number(s.replace(',', '.').replace('−', '-'))));
  return <input className="inp num" inputMode="decimal" value={t} onChange={(e) => {
    set(e.target.value);
    const x = read(e.target.value);
    if (e.target.value.trim() && Number.isFinite(x)) onChange(x);
  }} onBlur={() => set(String(v).replace('.', ','))} />;
}

function Icons({ v, onClose, onPick }: { v: string; onClose: () => void; onPick: (k: string) => void }) {
  return <Modal title="Icône" onClose={onClose}><div className="icg">{Object.entries(ICONS).map(([k, I]) => <button key={k} type="button" className={k === v ? 'on' : ''} aria-label={k} onClick={() => onPick(k)}><I size={24} strokeWidth={1.7} /></button>)}</div></Modal>;
}

type Draft = Omit<Btn, 'id'> & { id?: string };

function Panel({ b, was, c, panel, page, can, set, onClose, onSaved }: { b: Draft; was: Draft; c: Catalog | null; panel: string; page: string; can: (r: Right) => boolean; set: (b: Draft) => void; onClose: () => void; onSaved: (b: Draft | null) => void }) {
  const [icons, setIcons] = useState(false);
  const [step, setStep] = useState<number | null>(null);
  const [tell, setTell] = useState(false);
  const [busy, setBusy] = useState(false);
  const I = iconOf(b.icon);
  const speaks = b.steps.filter((s) => find(c, s.cmd)?.tells && !s.cmd.startsWith('newsroom.'));
  const auto = speaks.find((s) => !MINOR.includes(s.cmd)) ?? speaks[0];
  const telling = b.steps.filter((s, i, l) => find(c, s.cmd)?.tells && l.findIndex((x) => x.label === s.label) === i);
  const shown = b.tell ? (b.tell.cmd ? (telling.some((s) => s.label === b.tell!.label) ? `s${telling.findIndex((s) => s.label === b.tell!.label)}` : 'other') : 'none') : 'auto';
  const full = (s: Step) => `${NAMES[appOf(s.cmd)] ?? ''} · ${s.label}`;
  const run = async (f: () => Promise<void>) => {
    setBusy(true);
    await f().catch(report);
    setBusy(false);
  };
  const save = () => run(async () => {
    const r = await api<{ id: string }>('PUT', `/api/panels/${panel}/pages/${page}/buttons`, b);
    onSaved({ ...b, id: r.id });
  });
  const attempt = () => run(async () => {
    const r = await api<{ missed: Parameters<typeof missed>[1] }>('POST', '/api/try', { panel, steps: b.steps });
    if (r.missed.length) missed(b.name || 'Essai', r.missed);
    else toast('Toutes les actions sont passées');
  });
  const drop = async () => {
    if (await confirmDialog({ title: 'Supprimer ce bouton ?', message: was.name, confirm: 'Supprimer', danger: true })) await run(async () => {
      await api('DELETE', `/api/panels/${panel}/pages/${page}/buttons/${b.id}`);
      onSaved(null);
    });
  };
  const move = (from: number, to: number) => {
    const l = [...b.steps];
    l.splice(to, 0, ...l.splice(from, 1));
    set({ ...b, steps: l });
  };
  const same = JSON.stringify(b) === JSON.stringify(was);
  return (
    <aside className="insp bigi">
      <h3>{b.id ? was.name : 'Nouveau bouton'}<button type="button" aria-label="Fermer" onClick={onClose}><X size={20} /></button></h3>
      <div className="insc">
        <Field t="Bouton"><div className="row"><button type="button" className="icb" title="Changer l’icône" aria-label="Changer l’icône" onClick={() => setIcons(true)}><I size={24} /></button><input className="inp" maxLength={60} placeholder="Nom" value={b.name} onChange={(e) => set({ ...b, name: e.target.value })} /></div></Field>
        <Field t="Actions">
          {!!b.steps.length && (
            <div className="stp">
              {b.steps.map((s, i) => (
                <div key={`${i}${s.cmd}${s.label}`} data-step={i} onPointerDown={(e) => !(e.target as Element).closest('button') && drag('step', i, e, (to) => move(i, to))}>
                  <GripVertical size={16} /><Mark cmd={s.cmd} />
                  <span><small>{NAMES[appOf(s.cmd)]}</small><b title={s.label}>{s.label}</b></span>
                  <button type="button" title="Modifier" aria-label="Modifier" onClick={() => setStep(i)}><Pencil size={16} /></button>
                  <button type="button" title="Retirer" aria-label="Retirer" onClick={() => set({ ...b, steps: b.steps.filter((_, j) => j !== i) })}><X size={17} /></button>
                </div>
              ))}
            </div>
          )}
          <button type="button" className="btn" disabled={!c} onClick={() => setStep(b.steps.length)}><Plus size={16} />Ajouter une action</button>
        </Field>
        <Field t="Retour affiché">
          <Dropdown
            value={shown}
            options={[
              { value: 'auto', label: auto ? `Automatique · ${full(auto)}` : 'Automatique' },
              ...telling.map((s, i) => ({ value: `s${i}`, label: full(s) })),
              ...(shown === 'other' ? [{ value: 'other', label: full(b.tell!) }] : []),
              { value: 'none', label: 'Rien' },
              { value: 'pick', label: 'Autre chose…' },
            ]}
            onChange={(v) => (v === 'pick' ? setTell(true) : v !== 'other' && set({ ...b, tell: v === 'auto' ? null : v === 'none' ? NONE : telling[Number(v.slice(1))] }))}
          />
        </Field>
        <Field t="Déclencher"><Segmented value={b.trigger} options={(['press', 'hold', 'confirm'] as Trigger[]).map((t) => ({ value: t, label: HINT[t] || 'Appui' }))} onChange={(trigger) => set({ ...b, trigger })} /></Field>
      </div>
      <div className="row">
        {b.id && can('control.remove') && <button type="button" className="btn red" disabled={busy} onClick={() => void drop()}><Trash2 size={16} />Supprimer</button>}
        {can('control.press') && <button type="button" className="btn" disabled={busy || !b.steps.length} onClick={() => void attempt()}><Play size={16} />Essayer</button>}
        <button type="button" className="btn pri" disabled={busy || same || !b.name.trim()} onClick={() => void save()}>Enregistrer</button>
      </div>
      {icons && <Icons v={b.icon} onClose={() => setIcons(false)} onPick={(icon) => (set({ ...b, icon }), setIcons(false))} />}
      {step !== null && c && <Action c={c} v={b.steps[step] ?? null} onClose={() => setStep(null)} onSave={(s) => {
        const steps = [...b.steps];
        steps[step] = s;
        set({ ...b, steps, icon: b.icon || guess(s.cmd) });
        setStep(null);
      }} />}
      {tell && c && <Action c={c} v={b.tell?.cmd ? b.tell : null} only onClose={() => setTell(false)} onSave={(s) => (set({ ...b, tell: s }), setTell(false))} />}
    </aside>
  );
}

export function Edit({ w, can, hold }: { w: Wall; can: (r: Right) => boolean; hold: MutableRefObject<null | (() => Promise<boolean>)> }) {
  const now = useNow();
  const P = w.panel;
  const [page, setPage] = useState(P.pages[0]?.id ?? '');
  const [c, setC] = useState<Catalog | null>(null);
  const [was, setWas] = useState<Draft | null>(null);
  const [b, setB] = useState<Draft | null>(null);
  const g = P.pages.find((x) => x.id === page) ?? P.pages[0];
  const root = `/api/panels/${P.id}/pages`;
  useEffect(() => {
    if (can('control.buttons')) api<Catalog>('GET', '/api/catalog').then(setC, report);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const dirty = useRef(false);
  dirty.current = !!b && JSON.stringify(b) !== JSON.stringify(was);
  const free = useCallback(async () => !dirty.current || (await confirmDialog({ title: 'Abandonner les changements ?', message: 'Ce bouton n’est pas enregistré', confirm: 'Abandonner', danger: true })), []);
  useEffect(() => {
    hold.current = free;
    const leave = (e: BeforeUnloadEvent) => dirty.current && e.preventDefault();
    addEventListener('beforeunload', leave);
    return () => {
      hold.current = null;
      removeEventListener('beforeunload', leave);
    };
  }, [free, hold]);
  const open = async (d: Draft | null) => {
    if (d && b && d.at === b.at) return;
    if (!(await free())) return;
    setWas(d);
    setB(d);
  };
  const turn = async (id: string) => {
    if (id === g?.id || !(await free())) return;
    setWas(null);
    setB(null);
    setPage(id);
  };
  const move = (x: Btn, to: number) => void api('PUT', `${root}/${g!.id}/buttons/${x.id}`, { at: to }).then(() => {
    const at = (d: Draft | null) => d && { ...d, at: d.id === x.id ? to : d.at === to ? x.at : d.at };
    setWas(at);
    setB(at);
  }, report);
  const add = async () => {
    const name = await promptDialog({ title: 'Nouvelle page', label: 'Nom', placeholder: 'Lumière', confirm: 'Ajouter' });
    if (name?.trim() && (await free())) api<{ id: string }>('POST', root, { name }).then((r) => (setB(null), setWas(null), setPage(r.id)), report);
  };
  const menu = (e: React.MouseEvent, x: Page) => {
    const i = P.pages.indexOf(x);
    const shift = (d: number) => {
      const l = P.pages.map((y) => y.id);
      l.splice(i + d, 0, ...l.splice(i, 1));
      void api('PUT', root, l).catch(report);
    };
    const rename = async () => {
      const name = await promptDialog({ title: 'Renommer la page', label: 'Nom', value: x.name, confirm: 'Renommer' });
      if (name?.trim()) api('PUT', `${root}/${x.id}`, { name }).catch(report);
    };
    const drop = async () => {
      if (await confirmDialog({ title: 'Supprimer cette page ?', message: `${x.name}${x.buttons.length ? ` et ses ${x.buttons.length} boutons` : ''}`, confirm: 'Supprimer', danger: true })) api('DELETE', `${root}/${x.id}`).then(() => (setB(null), setWas(null)), report);
    };
    openContextMenu(e, [
      { label: 'Renommer', icon: <Pencil size={16} />, onClick: () => void rename() },
      { label: 'Déplacer à gauche', icon: <ArrowLeft size={16} />, disabled: !i, onClick: () => shift(-1) },
      { label: 'Déplacer à droite', icon: <ArrowRight size={16} />, disabled: i === P.pages.length - 1, onClick: () => shift(1) },
      ...(can('control.remove') ? (['sep', { label: 'Supprimer', icon: <Trash2 size={16} />, danger: true, disabled: P.pages.length < 2, onClick: () => void drop() }] as const) : []),
    ]);
  };
  const last = Math.max(-1, ...(g?.buttons.map((x) => x.at) ?? []));
  const rows = Math.min(6, Math.max(3, Math.floor((last + 1) / 5) + 1));
  const may = can('control.buttons');
  return (
    <div className={`cg ed3${b ? '' : ' one'}`}>
      <div className="col mid">
        <div className="mac edit" style={{ gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))` }}>
          {Array.from({ length: rows * 5 }, (_, at) => {
            const x = g?.buttons.find((y) => y.at === at);
            const mine = b?.at === at;
            const d = mine ? b : x;
            if (!d || (!x && !d.name)) return <button key={at} type="button" data-at={at} className={`free${mine ? ' sel' : ''}`} aria-label="Nouveau bouton" disabled={!may} onClick={() => void open({ at, icon: '', name: '', steps: [], tell: null, trigger: 'press' })}><Plus size={24} /></button>;
            const I = iconOf(d.icon);
            const t = x && w.tells[x.id];
            return <button key={x?.id ?? at} type="button" data-at={at} className={`${t?.tone ?? ''}${mine ? ' sel' : ''}`} disabled={!may} onPointerDown={(e) => x && drag('at', at, e, (to) => move(x, to))} onClick={() => x && void open(x)}><I size={30} strokeWidth={1.7} /><b>{d.name}</b><small>{saidTell(t, now) || HINT[d.trigger]}</small></button>;
          })}
        </div>
        <div className="btabs">
          {P.pages.map((x) => <button key={x.id} type="button" className={x === g ? 'on' : ''} onClick={(e) => (x === g && can('control.pages') ? menu(e, x) : void turn(x.id))} onContextMenu={(e) => can('control.pages') && menu(e, x)}>{x.name}{x === g && can('control.pages') && <Ellipsis size={18} />}</button>)}
          {can('control.pages') && <button type="button" title="Nouvelle page" aria-label="Nouvelle page" onClick={() => void add()}><Plus size={18} /></button>}
        </div>
      </div>
      {b && was && g && <Panel key={was.id ?? `n${was.at}`} b={b} was={was} c={c} panel={P.id} page={g.id} can={can} set={setB} onClose={() => void open(null)} onSaved={(d) => (setWas(d), setB(d))} />}
    </div>
  );
}
