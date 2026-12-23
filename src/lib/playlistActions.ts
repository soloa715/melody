// Making and changing playlists, shared by the sidebar and the phone's Library page.

import { api, isPhone, pickSavePath } from './api';
import { imports } from './imports.svelte';
import { ask, library, menu, nav, toast } from './state.svelte';

export async function newPlaylist() {
  const name = await ask('New playlist', 'Playlist name');
  if (!name) return;
  const p = await api.createPlaylist(name);
  await library.refreshPlaylists();
  nav.go({ name: 'playlist', id: p.id });
}

export function playlistMenu(e: MouseEvent, id: string, name: string) {
  menu.show(e, [
    {
      label: 'Rename…',
      action: async () => {
        const n = await ask('Rename playlist', 'Playlist name', name);
        if (n) {
          await api.renamePlaylist(id, n);
          await library.refreshPlaylists();
        }
      },
    },
    imports.linkOf(id)
      ? { label: 'Sync with Spotify now', action: () => imports.sync(id) }
      : {
          label: 'Follow a Spotify playlist…',
          action: async () => {
            const link = await ask('Follow a Spotify playlist', 'Link of the Spotify playlist');
            if (link) await imports.spotify(link, id);
          },
        },
    // Android's save dialog doesn't give Melody a path it can write to.
    ...(isPhone
      ? []
      : [
          {
            label: 'Export as M3U…',
            action: async () => {
              const path = await pickSavePath(`${name}.m3u8`);
              if (!path) return;
              try {
                await api.exportPlaylist(id, path);
                toast(`Saved ${name}`);
              } catch (e) {
                toast(String(e), 'error');
              }
            },
          },
        ]),
    {
      label: 'Delete',
      danger: true,
      action: async () => {
        await api.deletePlaylist(id);
        await library.refreshPlaylists();
        if (nav.route.name === 'playlist' && nav.route.id === id) nav.go({ name: 'home' });
        toast(`Deleted ${name}`);
      },
    },
  ]);
}
