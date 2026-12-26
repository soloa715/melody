// Finds the audio of YouTube songs quickly, with YouTube.js (MIT). Melody bundles this into
// one file (see fetch-tools.mjs) and keeps it running in Deno while music plays, which
// takes a fraction of the time that starting yt-dlp for every song does. Whatever goes
// wrong here, Melody asks yt-dlp instead.
//
// One JSON object per line. In: {id, video, low}. Out: {id, url, …} or {id, error}.

import { Constants, Innertube, Log } from 'youtubei.js/web';

Log.setLevel(Log.Level.NONE);

// The player script is only needed to unscramble addresses; this client's are plain.
const CLIENT = 'VISIONOS';
let session = null;
const connect = () =>
  (session ??= Innertube.create({ retrieve_player: false }).catch((e) => {
    session = null;
    throw e;
  }));

async function find({ video, low }) {
  const yt = await connect();
  const info = await yt.getBasicInfo(video, { client: CLIENT });
  const status = info.playability_status?.status;
  if (status !== 'OK') throw new Error(info.playability_status?.reason || status || 'no answer');
  if (info.basic_info.is_live) throw new Error('live');
  if (info.basic_info.id !== video) throw new Error('another video');
  const audio = (info.streaming_data?.adaptive_formats ?? []).filter(
    // m4a plays in every webview; not a quieter or dubbed copy of the sound.
    (f) => f.has_audio && !f.has_video && f.url && f.mime_type.startsWith('audio/mp4') && !f.is_drc,
  );
  const original = audio.filter((f) => f.is_original !== false && !f.is_dubbed);
  const list = (original.length ? original : audio).sort((a, b) => b.bitrate - a.bitrate);
  const best = low ? list.at(-1) : list[0];
  if (!best) throw new Error('no plain audio');
  return {
    url: best.url,
    format_id: String(best.itag),
    duration: info.basic_info.duration ?? 0,
    agent: Constants.CLIENTS[CLIENT].USER_AGENT,
  };
}

const out = new TextEncoder();
async function answer(line) {
  let ask;
  try {
    ask = JSON.parse(line);
  } catch {
    return;
  }
  let a;
  try {
    a = await find(ask);
  } catch (e) {
    // Maybe the session went stale: the next song starts a new one.
    session = null;
    a = { error: String(e?.message ?? e) };
  }
  Deno.stdout.writeSync(out.encode(JSON.stringify({ id: ask.id, ...a }) + '\n'));
}

connect().catch(() => {});
let rest = '';
for await (const chunk of Deno.stdin.readable.pipeThrough(new TextDecoderStream())) {
  const lines = (rest + chunk).split('\n');
  rest = lines.pop();
  for (const l of lines) if (l.trim()) answer(l);
}
