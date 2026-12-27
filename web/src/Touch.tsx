// La page qu'on touche : le conducteur et l'équipe, les compteurs et les boutons, les vidéos et l'écoute.
import { useEffect, useMemo, useRef, useState } from 'react';
import { confirmDialog, toast } from '@strata/ui';
import { ArrowDown, Check, Headphones, Pause, Play, SkipForward, Square, Timer } from 'lucide-react';
import { api, report, said } from './api';
import { NAMES, iconOf } from './icons';
import { heard, listen, meter, useSolo, useView } from './live';
import type { Btn, Input, Item, Me, Player, Right, Rundown, Tell, Trigger, Wall } from './types';
import { left, useNow } from './util';

export const HINT: Record<Trigger, string> = { press: '', hold: 'Appui long', confirm: 'Avec confirmation' };
const HOLD = 700;

export type Miss = { step: number; app: string; why: string; held: string };

/** Ce qui n'est pas passé, dit tout de suite. */
export function missed(name: string, l: Miss[]) {
  const held = l.find((m) => m.held);
  for (const m of l) if (!m.held) toast(`${name} : ${NAMES[m.app] ?? m.app}, ${low(said(m.why))}`, 'error');
  if (held) void take(held.app, held.held, held.why);
}

const HELD = /^(?:this channel is controlled by |in the hands of )?(.+?)(?: has control of this channel)?$/;

/** Un autre poste commande : la main se prend, comme dans la page du plugin. */
async function take(app: string, at: string, why: string) {
  const who = HELD.exec(why)?.[1] ?? 'un autre poste';
  const what = NAMES[app] ?? app;
  if (await confirmDialog({ title: `${what} est commandé par ${who}`, message: 'Prenez la main, puis appuyez de nouveau', confirm: 'Prendre la main' }))
    await api('POST', '/api/hand', { app, at }).then(() => toast(`Vous avez la main sur ${what}`), report);
}

const low = (t: string) => t.charAt(0).toLowerCase() + t.slice(1);

export function saidTell(t: Tell | undefined, now: number) {
  if (!t) return '';
  const time = t.until ? left(Math.max(0, t.until - now)) : t.secs !== undefined ? left(t.secs * 1000) : '';
  return [t.text, time].filter(Boolean).join(' · ');
}

function Key({ b, t, panel, busy, can }: { b: Btn; t?: Tell; panel: string; busy: boolean; can: boolean }) {
  const now = useNow();
  const I = iconOf(b.icon);
  const timer = useRef(0);
  const [down, setDown] = useState(false);
  const fire = () => api<{ missed: Miss[] }>('POST', `/api/panels/${panel}/buttons/${b.id}/press`).then((r) => missed(b.name, r.missed), report);
  const stop = () => {
    clearTimeout(timer.current);
    setDown(false);
  };
  useEffect(() => () => clearTimeout(timer.current), []);
  const start = () => {
    if (b.trigger !== 'hold' || down) return;
    setDown(true);
    timer.current = window.setTimeout(() => (setDown(false), void fire()), HOLD);
  };
  const click = async () => {
    if (b.trigger === 'hold') return;
    if (b.trigger === 'confirm' && !(await confirmDialog({ title: `${b.name} ?`, confirm: 'Lancer' }))) return;
    void fire();
  };
  return (
    <button
      type="button"
      className={`${t?.tone ?? ''}${busy ? ' busy' : ''}${down ? ' down' : ''}`}
      style={{ gridArea: `${Math.floor(b.at / 5) + 1} / ${(b.at % 5) + 1}` }}
      disabled={!can}
      onClick={() => void click()}
      onPointerDown={(e) => !e.button && start()}
      onPointerUp={stop}
      onPointerLeave={stop}
      onPointerCancel={stop}
      onKeyDown={(e) => !e.repeat && (e.key === 'Enter' || e.key === ' ') && start()}
      onKeyUp={stop}
      onContextMenu={(e) => e.preventDefault()}
    >
      <I size={30} strokeWidth={1.7} />
      <b>{b.name}</b>
      <small>{t?.until && t.text ? <><span className="w">{t.text} · </span>{saidTell({ ...t, text: '' }, now)}</> : saidTell(t, now) || HINT[b.trigger]}</small>
    </button>
  );
}

/** Où en est le conducteur : celui à l'antenne, le suivant, ce qui reste. */
function progress(r: Rundown | null, now: number) {
  if (!r) return null;
  const i = r.air ? r.items.findIndex((x) => x.id === r.air!.story) : -1;
  const cur: Item | undefined = r.items[i];
  const rest = cur ? r.air!.since + cur.secs * 1000 - now : 0;
  const after = r.items.slice(i + 1);
  // Un sujet qui déborde décale tout : ce qui suit part de maintenant.
  let t = Math.max(0, rest);
  let video: { title: string; ms: number } | null = null;
  for (const x of after) {
    if (x.video && !video) video = { title: x.title, ms: t };
    t += x.secs * 1000;
  }
  return { i, cur, rest, next: after[0], video: r.air ? video : null, over: r.air ? now + t - r.end : 0 };
}
type Progress = ReturnType<typeof progress>;

function Count({ r, p, now }: { r: Rundown | null; p: Progress; now: number }) {
  const wait = r && !r.air && now < r.start;
  const v = p?.video;
  return (
    <div className="cnt3">
      <div><small>{wait ? 'Début dans' : 'Fin d’émission'}</small><b>{r ? left((wait ? r.start : r.end) - now) : '–'}</b></div>
      <div><small>Ce sujet</small><b>{p?.cur ? left(p.rest) : '–'}</b></div>
      <div className={v ? 'warn' : ''}><small>{v ? `${v.title} dans` : 'Vidéo dans'}</small><b>{v ? left(v.ms) : '–'}</b></div>
    </div>
  );
}

function Conduct({ w, p, can }: { w: Wall; p: Progress; can: boolean }) {
  const r = w.rundown;
  const on = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    // La liste seule : sur un téléphone, la page ne bouge pas.
    const e = on.current;
    const l = e?.parentElement;
    if (e && l) l.scrollTo({ top: e.offsetTop - l.offsetTop - (l.clientHeight - e.offsetHeight) / 2, behavior: 'smooth' });
  }, [r?.air?.story]);
  const last = !!r?.air && !p?.next;
  const go = async () => {
    if (last && !(await confirmDialog({ title: 'Terminer l’émission ?', message: 'Le conducteur quitte l’antenne', confirm: 'Terminer' }))) return;
    setBusy(true);
    await api('POST', `/api/panels/${w.panel.id}/rundown`, { op: last ? 'stop' : 'next' }).catch(report);
    setBusy(false);
  };
  const over = Math.round((p?.over ?? 0) / 1000);
  return (
    <section className="box grow">
      <header><span>Conducteur</span>{!!r?.air && Math.abs(over) >= 1 && <span className={`over${over < 0 ? ' under' : ''}`} title={over > 0 ? 'En retard sur la fin prévue' : 'En avance sur la fin prévue'}><Timer size={16} />{over > 0 ? '+' : '−'}{left(Math.abs(over) * 1000)}</span>}</header>
      {r?.items.length ? (
        <>
          <div className="rdn">
            {r.items.map((x, i) => {
              const k = i === p!.i ? 'air' : r.air && i < p!.i ? 'done' : i === p!.i + 1 ? 'next' : '';
              return <div key={x.id} ref={k === 'air' ? on : undefined} className={k}><i>{x.n}</i><b>{x.title}</b><time>{k === 'air' ? left(p!.rest) : left(x.secs * 1000)}</time></div>;
            })}
          </div>
          {can && <div className="end2"><button type="button" className="bigb" disabled={busy} onClick={() => void go()}>{last ? <Check size={22} /> : r.air ? <ArrowDown size={22} /> : <Play size={22} />}{last ? 'Terminer' : r.air ? 'Suivant' : 'Démarrer'}</button></div>}
        </>
      ) : <p className="none">{!w.newsroom ? 'Newsroom ne répond pas' : r ? 'Conducteur vide' : 'Aucune émission aujourd’hui'}</p>}
    </section>
  );
}

const ROLES: Record<string, string> = { presenter: 'Présentation', columnist: 'Chronique', guest: 'Invité', journalist: 'Journaliste', camera: 'Image', sound: 'Son', editor: 'Montage', crew: 'Équipe' };
const hue = (n: string) => [...n].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7);
const initials = (n: string) => n.split(/\s+/).filter(Boolean).slice(0, 2).map((x) => x[0]!.toUpperCase()).join('');

function Team({ l }: { l: Rundown['team'] }) {
  return (
    <section className="box team-b"><header><span>Équipe</span></header>
      <div className="team">{l.map((p) => <div key={p.name}><span className="face" style={{ background: `linear-gradient(140deg, hsl(${hue(p.name)} 60% 56%), hsl(${(hue(p.name) + 40) % 360} 55% 36%))` }}>{initials(p.name)}</span><span><b>{p.name}</b><small>{ROLES[p.role] ?? p.role}</small></span></div>)}</div>
    </section>
  );
}

function Video({ p, id, panel, can }: { p: Player; id?: string; panel: string; can: boolean }) {
  const now = useNow();
  const ref = useView(id);
  const on = p.state === 'playing';
  const rest = p.until ? Math.max(0, p.until - now) : p.left;
  const send = (cmd: string) => void api('POST', `/api/panels/${panel}/players/${encodeURIComponent(p.id)}/${cmd}`).catch((e: Error) => /^this channel is controlled by /.test(e.message) ? take('air', p.id, e.message) : report(e));
  return (
    <div className="ply2">
      <div className="pp">{id ? <canvas ref={ref} width={16} height={9} /> : <small>À relier dans le Routage</small>}{on && <span className="pil air">Antenne</span>}</div>
      <div className="pi"><small>{p.name}</small><b className={p.error ? 'ko' : ''} title={p.error || p.clip}>{p.error ? 'En erreur' : p.clip || 'Vide'}</b><span className="tcx">{p.total ? `${on ? '−' : ''}${left(rest)}` : '–'}</span></div>
      <i className="pr"><i style={{ width: `${p.total ? Math.min(100, 100 - (rest / p.total) * 100) : 0}%` }} /></i>
      {can && (
        <div className="pk">
          <button type="button" className={on ? 'go' : ''} aria-label={on ? 'Pause' : 'Lire'} disabled={!p.clip} onClick={() => send(on ? 'pause' : 'play')}>{on ? <Pause size={24} /> : <Play size={24} />}</button>
          <button type="button" aria-label="Arrêter" onClick={() => send('stop')}><Square size={22} /></button>
          <button type="button" aria-label="Vidéo suivante" onClick={() => send('next')}><SkipForward size={24} /></button>
        </div>
      )}
    </div>
  );
}

/** Une source : ses niveaux, et un doigt pour l'écouter. */
function Ear({ i, can }: { i: Input; can: boolean }) {
  const on = useSolo((s) => s.solo === i.id);
  const bar = useRef<HTMLElement>(null);
  useEffect(() => {
    const stop = meter(i.id);
    let f = 0;
    const draw = (t: number) => {
      const v = Math.max(-60, ...(heard(i.id, t)?.slice(0, 2) ?? [-60]));
      if (bar.current) bar.current.style.clipPath = `inset(0 ${(-v / 60) * 100}% 0 0 round 3px)`;
      f = requestAnimationFrame(draw);
    };
    f = requestAnimationFrame(draw);
    return () => (cancelAnimationFrame(f), stop());
  }, [i.id]);
  return <button type="button" className={on ? 'on' : ''} aria-pressed={on} disabled={!can} onClick={() => listen(on ? null : i.id)}><Headphones size={20} /><b title={i.name}>{i.name}</b><span className="lvl"><i ref={bar} /></span></button>;
}

export function Touch({ w, can, me }: { w: Wall; can: (r: Right) => boolean; me: Me }) {
  const now = useNow();
  const [page, setPage] = useState('');
  const P = w.panel;
  const g = P.pages.find((x) => x.id === page) ?? P.pages[0];
  const p = progress(w.rundown, now);
  const solo = useSolo((s) => s.solo);
  const ears = useMemo(() => w.inputs.filter((i) => i.audio && (!P.listen.length || P.listen.includes(i.id))), [w.inputs, P.listen]);
  // Une source qui n'est plus là ne s'écoute plus.
  useEffect(() => {
    if (solo && !ears.some((i) => i.id === solo)) listen(null);
  }, [solo, ears]);
  const rows = Math.max(3, ...(g?.buttons.map((b) => Math.floor(b.at / 5) + 1) ?? []));
  const players = P.players.map((id) => w.players[id]).filter(Boolean);
  const link = me.user.admin && me.cockpit ? `${me.cockpit}reglages/flux/routage` : null;
  return (
    <div className="cg">
      <div className="col">
        <Conduct w={w} p={p} can={can('control.rundown')} />
        {!!w.rundown?.team.length && <Team l={w.rundown.team} />}
      </div>
      <div className="col mid">
        <Count r={w.rundown} p={p} now={now} />
        <div className="mac" style={{ gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))` }}>
          {g?.buttons.map((b) => <Key key={b.id} b={b} t={w.tells[b.id]} panel={P.id} busy={w.running.includes(b.id)} can={can('control.press')} />)}
          {!g?.buttons.length && <p className="none">Aucun bouton</p>}
        </div>
        {P.pages.length > 1 && <div className="btabs">{P.pages.map((x) => <button key={x.id} type="button" className={x === g ? 'on' : ''} onClick={() => setPage(x.id)}>{x.name}</button>)}</div>}
      </div>
      <div className="col">
        {!!P.players.length && <section className="box"><header><span>Vidéos</span></header>{players.length ? players.map((x) => <Video key={x.id} p={x} id={w.inputs.find((i) => i.video && i.source === `plugin/air/${x.id}`)?.id} panel={P.id} can={can('control.players')} />) : <p className="none">{w.airDown ? 'Air ne répond pas' : 'Ces players n’existent plus'}</p>}</section>}
        <section className="box grow"><header><span>Écoute</span></header>{ears.length ? <div className="lis">{ears.map((i) => <Ear key={i.id} i={i} can={can('control.listen')} />)}</div> : <p className="none">{link ? <a className="btn" href={link} target="_blank" rel="noreferrer">Relier des sources</a> : 'Aucune source reliée'}</p>}</section>
      </div>
    </div>
  );
}
