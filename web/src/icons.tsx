// Les icônes d'un bouton, et les logos des plugins.
import { AlarmClock, AppWindow, ArrowRight, AudioLines, Award, Bell, Camera, CameraOff, Check, CircleDot, Clapperboard, Clock, Cloud, Disc, DoorOpen, Eye, EyeOff, Film, Flag, Flame, Globe, Hand, Headphones, Heart, House, Image, Images, Info, Layers, LayoutGrid, Lightbulb, LightbulbOff, List, Lock, Map, Megaphone, MessageSquare, Mic, MicOff, Monitor, MonitorPlay, Music, Newspaper, Pause, Phone, PhoneOff, Play, Podcast, Power, Radio, RotateCcw, Shuffle, Siren, SkipForward, Sparkles, Square, Star, Sun, Timer, Trophy, Type, User, Users, Video, VideoOff, Volume2, VolumeX, Wand, Zap, type LucideIcon } from 'lucide-react';

export const ICONS: Record<string, LucideIcon> = {
  play: Play, pause: Pause, stop: Square, next: SkipForward, video: Video, 'video-off': VideoOff, film: Film, clap: Clapperboard, rec: CircleDot, disc: Disc,
  type: Type, image: Image, images: Images, sparkles: Sparkles, layers: Layers, wand: Wand, list: List, news: Newspaper, map: Map, info: Info,
  music: Music, waves: AudioLines, mic: Mic, 'mic-off': MicOff, sound: Volume2, mute: VolumeX, phones: Headphones, megaphone: Megaphone, bell: Bell, podcast: Podcast,
  camera: Camera, 'camera-off': CameraOff, monitor: Monitor, 'monitor-play': MonitorPlay, grid: LayoutGrid, window: AppWindow, eye: Eye, 'eye-off': EyeOff, globe: Globe, radio: Radio,
  light: Lightbulb, 'light-off': LightbulbOff, sun: Sun, power: Power, zap: Zap, flame: Flame, siren: Siren, lock: Lock, door: DoorOpen, house: House,
  phone: Phone, 'phone-off': PhoneOff, user: User, users: Users, hand: Hand, message: MessageSquare, cloud: Cloud, timer: Timer, clock: Clock, alarm: AlarmClock,
  reset: RotateCcw, shuffle: Shuffle, arrow: ArrowRight, check: Check, star: Star, heart: Heart, flag: Flag, award: Award, trophy: Trophy,
};
export const iconOf = (k: string) => ICONS[k] ?? Zap;

/** L'icône proposée d'après la première action. */
export const OF: Record<string, string> = {
  'air.play': 'video', 'air.load': 'film', 'air.pause': 'pause', 'air.stop': 'stop', 'air.next': 'next', 'air.rec': 'rec', 'air.recStop': 'stop',
  'sound.stop': 'mute', 'sound.fade': 'mute', 'sound.stopAll': 'mute', 'sound.fadeAll': 'mute', 'graphics.take': 'type', 'graphics.out': 'type',
  'call.mute': 'mic-off', 'call.unmute': 'mic', 'call.hang': 'phone-off', 'display.air': 'radio', 'display.message': 'message', 'livecut.rec': 'rec',
  sound: 'music', graphics: 'image', call: 'phone', multiview: 'grid', restream: 'globe', newsroom: 'list', osc: 'light', wait: 'timer',
};
export const guess = (cmd: string) => OF[cmd] ?? OF[cmd.split('.')[0]] ?? 'zap';

const files = import.meta.glob<string>('./logos/*.svg', { eager: true, import: 'default', query: '?url' });
export const Logo = ({ app, s = 28 }: { app: string; s?: number }) => <img src={files[`./logos/${app}.svg`]} width={s} height={s} alt="" draggable={false} />;

export const NAMES: Record<string, string> = { air: 'Air', sound: 'Sound', graphics: 'Graphics', call: 'Call', multiview: 'Multiview', display: 'Display', livecut: 'LiveCut', restream: 'Restream', newsroom: 'Newsroom', osc: 'Message OSC', wait: 'Attendre' };
export const appOf = (cmd: string) => cmd.split('.')[0];
