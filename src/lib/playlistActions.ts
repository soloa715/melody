// Making and changing playlists, shared by the sidebar and the phone's Library page.

import { api, isPhone, pickSavePath, type Track } from './api';
import { downloads } from './downloads.svelte';
import { imports } from './imports.svelte';
import { looks, pickCover } from './looks.svelte';
import { ask, library, menu, nav, saveOnline, toast, type MenuItem } from './state.svelte';

export async function newPlaylist() {
  const name = await ask('New playlist', 'Playlist name');
  if (!name) return;
  const p = await api.createPlaylist(name);
  await library.refreshPlaylists();
  nav.go({ name: 'playlist', id: p.id });
}

/** Pin, folder and cover: for playlists and smart playlists. */
export function lookMenu(id: string): MenuItem[] {
  const look = looks.of(id);
  const move = (folder: string) => {
    looks.set(id, { folder });
    if (folder) looks.toggle(folder, true);
  };
  return [
    {
      label: look.pinned ? 'Unpin' : 'Pin to the top',
      action: () => looks.set(id, { pinned: !look.pinned }),
    },
    {
      label: 'Move to a folder',
      submenu: [
        {
          label: 'New folder…',
          action: async () => {
            const n = await ask('New folder', 'Folder name');
            if (n) move(n);
          },
        },
        ...looks.folders
          .filter((f) => f !== look.folder)
          .map((f) => ({ label: f, action: () => move(f) })),
        ...(look.folder ? [{ label: `Take out of ${look.folder}`, action: () => move('') }] : []),
      ],
    },
    { label: look.cover ? 'Change the cover…' : 'Choose a cover…', action: () => ownCover(id) },
    ...(look.cover
      ? [{ label: 'Remove the cover', action: () => looks.set(id, { cover: '' }) }]
      : []),
  ];
}

export async function ownCover(id: string) {
  try {
    const cover = await pickCover();
    if (cover) await looks.set(id, { cover });
  } catch (e) {
    toast(String(e), 'error');
  }
}

export function folderMenu(e: MouseEvent, name: string) {
  menu.show(e, [
    {
      label: 'Rename folder…',
      action: async () => {
        const n = await ask('Rename folder', 'Folder name', name);
        if (n && n !== name) looks.renameFolder(name, n);
      },
    },
    { label: 'Remove folder, keep its playlists', action: () => looks.renameFolder(name, '') },
  ]);
}

export function playlistMenu(e: MouseEvent, id: string, name: string) {
  menu.show(e, [
    ...lookMenu(id),
    { separator: true, label: '' },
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
      action: () => deletePlaylist(id, name),
    },
  ]);
}

export async function deletePlaylist(id: string, name: string) {
  const songs = (await api.getPlaylistTracks(id)).map((t) => t.id);
  const linked = !!imports.linkOf(id);
  const look = looks.of(id);
  await api.deletePlaylist(id);
  downloads.keep(id, false);
  await library.refreshPlaylists();
  if (nav.route.name === 'playlist' && nav.route.id === id) nav.go({ name: 'home' });
  // One that follows Spotify would come back without its link, so it can't be undone.
  toast(
    `Deleted ${name}`,
    'info',
    linked
      ? undefined
      : async () => {
          const p = await api.createPlaylist(name);
          await api.setPlaylistTracks(p.id, songs);
          await looks.set(p.id, look);
          await library.refreshPlaylists();
          nav.go({ name: 'playlist', id: p.id });
        },
  );
}

/** Makes a playlist of songs, such as the queue. */
export async function saveAsPlaylist(tracks: Track[]) {
  const name = await ask('Save as a playlist', 'Playlist name');
  if (!name) return;
  const p = await api.createPlaylist(name);
  await saveOnline(tracks);
  await api.addToPlaylist(
    p.id,
    tracks.map((t) => t.id),
  );
  await library.refreshPlaylists();
  toast(`Saved ${name}`);
}
