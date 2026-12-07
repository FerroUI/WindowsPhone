import assert from 'node:assert/strict';

// Controlled collection workflows and actual playback of generated local silence.
// No remote service, host file picker or device permission is used.
export async function verifyMediaLibraries(ctx) {
  const {page, check, state, snapshot, until, capture, centre, control, rawControl, clickName, clickLabel,
    textPresent, isRoute, reload, edit} = ctx;
  const original = await state();
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, {lock_timeout: 0, reduced_motion: true});
  fixture.events = []; fixture.alarms = [];
  for (const app of ['Music', 'Video', 'Photos']) if (!fixture.installed.includes(app)) fixture.installed.push(app);
  fixture.app_data ||= {};
  for (const id of ['phone.music', 'phone.video', 'phone.photos']) delete fixture.app_data[id];
  const base = fixture.next_id;
  fixture.next_id += 6;
  const songA = base, songB = base + 1, clip = base + 2, photoA = base + 3, photoB = base + 4;
  fixture.tracks = [
    {id: songA, title: 'Library song A', artist: 'Test artist', source: 'media:library-test-a', duration_seconds: 0, media_kind: 'audio'},
    {id: songB, title: 'Library song B', artist: 'Test artist', source: 'media:library-test-b', duration_seconds: 0, media_kind: 'audio'},
    {id: clip, title: 'Library video', artist: '', source: 'media:library-test-video', duration_seconds: 0, media_kind: 'video'},
  ];
  fixture.photos = [
    {id: photoA, name: 'Album photo A', source: 'forest', favorite: false},
    {id: photoB, name: 'Album photo B', source: 'forest', favorite: true},
  ];
  const load = async data => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(data))})`);
    await isRoute('Start');
  };
  const open = async app => {
    await page.evaluate(`phoneApp.openApp(${JSON.stringify(app)})`);
    await isRoute({App: app});
  };
  const saved = async id => (await state()).app_data?.[id];
  // Power state is intentionally transient and is not changed by importing
  // a saved document. Restore it explicitly if an assertion interrupted the
  // locked-player scenario, so later independent suites can still run.
  const restoreUnlocked = async () => {
    if ((await snapshot()).elements.some(element => element.name === 'PhoneScreenOff')) {
      await page.evaluate('phoneApp.hardwareKey("power")');
      await until(async () => !(await snapshot()).elements.some(element =>
        element.name === 'PhoneScreenOff'), 'media fixture wakes for cleanup');
    }
    if ((await snapshot()).elements.some(element => element.name === 'PhoneVolumePanel'))
      await clickLabel('Close volume controls');
    if ((await snapshot()).elements.some(element => element.hit && element.automationName === 'Unlock'))
      await clickLabel('Unlock');
  };
  let failure;
  await load(fixture);
  try {
    await check('volume mini player uses real host playback, source-bound transport and the current-player link', async () => {
      await page.evaluate(`(async()=>{
        const {putAssets}=await import('./phone-storage.js');
        const length=8000*45,bytes=new ArrayBuffer(44+length*2),view=new DataView(bytes);
        const tag=(offset,value)=>[...value].forEach((c,i)=>view.setUint8(offset+i,c.charCodeAt(0)));
        tag(0,'RIFF');view.setUint32(4,36+length*2,true);tag(8,'WAVE');tag(12,'fmt ');
        view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,1,true);
        view.setUint32(24,8000,true);view.setUint32(28,16000,true);view.setUint16(32,2,true);
        view.setUint16(34,16,true);tag(36,'data');view.setUint32(40,length*2,true);
        await putAssets(['a','b'].map(name=>({key:'media:library-test-'+name,
          name:'Local silence '+name+'.wav',mime:'audio/wav',kind:'audio',bytes})));
      })()`);
      await open('Music'); await clickLabel('songs'); await clickLabel('Library song A');
      await clickName('HardwareStart'); await isRoute('Start');
      const clickVolumeControl = async name => {
        if (!(await snapshot()).elements.some(element => element.name === name && element.hit)) {
          await clickLabel('Volume up');
        }
        const target = await rawControl(element => element.name === name, name);
        await page.click(...centre(target));
      };
      await clickLabel('Volume up');
      await until(async()=> (await snapshot()).elements.some(element=>
        element.name==='VolumeTransport-toggle'&&element.automationName==='Pause playback'), 'host confirms local silence playback');
      await textPresent('Test artist'); await textPresent('Library song A');
      await capture('volume-mini-player-playing');
      await clickVolumeControl('VolumeTransport-toggle');
      await until(async()=> (await snapshot()).elements.some(element=>
        element.name==='VolumeTransport-toggle'&&element.automationName==='Resume playback'), 'host confirms pause');
      await clickVolumeControl('VolumeTransport-toggle');
      await until(async()=> (await snapshot()).elements.some(element=>
        element.name==='VolumeTransport-toggle'&&element.automationName==='Pause playback'), 'host confirms resume');
      await clickVolumeControl('VolumeTransport-next'); await textPresent('Library song B');
      assert.equal((await snapshot()).elements.find(element=>element.name==='VolumeTransport-next').enabled,false,
        'the finite queue disables next at its end');
      await clickVolumeControl('VolumeTransport-previous'); await textPresent('Library song A');
      await clickVolumeControl('VolumeNowPlaying'); await isRoute({App:'Music'});
      await until(async()=> (await snapshot()).elements.some(element=>
        element.automationName==='queue · 2 items'), 'return link selects the real player pane and retains its queue');
      assert(!(await snapshot()).elements.some(element=>element.name==='PhoneVolumePanel'));
      await capture('volume-mini-player-return-to-player');
      await clickName('HardwareStart'); await clickLabel('Power and lock');
      await control(element=>element.name==='PhoneScreenOff','screen off after Power');
      await clickLabel('Power and lock'); await clickLabel('Volume up');
      await textPresent('Library song A');
      assert(!(await snapshot()).elements.some(element=>element.name==='VolumeNowPlaying'),
        'locked playback metadata cannot navigate into an app');
      await clickName('VolumeTransport-toggle');
      await until(async()=> (await snapshot()).elements.some(element=>
        element.name==='VolumeTransport-toggle'&&element.automationName==='Resume playback'), 'locked playback controls remain usable');
      await capture('volume-mini-player-locked');
      await clickLabel('Close volume controls'); await clickLabel('Unlock');
      assert.deepEqual((await state()).tracks,fixture.tracks,'transport and navigation preserve the media library');
      await load(fixture);
    });
    await check('Music playlists select, reorder, rename and survive a real reload without changing media files', async () => {
      await open('Music');
      await clickLabel('playlists'); await clickLabel('new playlist');
      await edit('FormField0', 'Road trip'); await clickLabel('save');
      await clickLabel('Library song B'); await clickLabel('Library song A'); await clickLabel('done');
      await until(async () => (await saved('phone.music'))?.playlists.groups[0]?.items.length === 2, 'playlist selection committed');
      assert.deepEqual((await saved('phone.music')).playlists.groups[0].items, [songA, songB]);
      await clickLabel('move up: Library song B');
      await until(async () => (await saved('phone.music')).playlists.groups[0].items[0] === songB, 'playlist reordered');
      await clickLabel('rename'); await edit('FormField0', 'Commute'); await clickLabel('save');
      await capture('music-persisted-playlist');
      const expected = await saved('phone.music');
      await reload(); await open('Music'); await clickLabel('playlists'); await clickLabel('Commute');
      assert.deepEqual(await saved('phone.music'), expected);
      await textPresent('Commute');
      await clickLabel('delete'); await clickLabel('confirm');
      await until(async () => !(await saved('phone.music')).playlists.groups.length, 'playlist deleted');
      assert.deepEqual((await state()).tracks, fixture.tracks, 'deleting a playlist never removes or rewrites files');
    });
    await check('Video playlists use an independent namespace and expose only video selections', async () => {
      await open('Video'); await clickLabel('playlists'); await clickLabel('new playlist');
      await edit('FormField0', 'Watch later'); await clickLabel('save');
      assert(!(await snapshot()).elements.some(element => element.hit && element.automationName === 'Library song A'));
      await clickLabel('Library video'); await clickLabel('done');
      await until(async () => (await saved('phone.video'))?.playlists.groups[0]?.items[0] === clip, 'video playlist saved');
      assert.deepEqual((await saved('phone.video')).playlists.groups[0].items, [clip]);
      assert.equal((await saved('phone.music')).playlists.groups.length, 0);
      await capture('video-persisted-playlist');
    });
    await check('Photos albums select, rename photos, survive restore, and remove membership without deleting originals', async () => {
      await open('Photos'); await clickLabel('albums'); await clickLabel('more'); await clickLabel('new album');
      await edit('FormField0', 'Family'); await clickLabel('save');
      await clickLabel('Album photo A'); await clickLabel('Album photo B'); await clickLabel('done');
      await until(async () => (await saved('phone.photos'))?.albums.groups[0]?.items.length === 2, 'album saved');
      assert.deepEqual((await saved('phone.photos')).albums.groups[0].items, [photoA, photoB]);
      await capture('photos-persisted-album');
      await clickLabel('Album photo A'); await clickLabel('more'); await clickLabel('rename photo');
      await edit('FormField0', 'Family portrait'); await clickLabel('save');
      await until(async () => (await state()).photos.find(photo => photo.id === photoA)?.name === 'Family portrait', 'photo renamed');
      await clickName('HardwareBack');
      const roundtrip = await state(); await load(roundtrip); await open('Photos'); await clickLabel('albums'); await clickLabel('Family');
      assert.deepEqual(await saved('phone.photos'), roundtrip.app_data['phone.photos']);
      await clickLabel('Family portrait'); await clickLabel('more'); await clickLabel('remove from album');
      await until(async () => (await saved('phone.photos')).albums.groups[0].items.length === 1, 'only album membership removed');
      assert.deepEqual((await state()).photos, roundtrip.photos);
      await clickLabel('more'); await clickLabel('delete album'); await clickLabel('confirm');
      await until(async () => !(await saved('phone.photos')).albums.groups.length, 'album deleted');
      assert.deepEqual((await state()).photos, roundtrip.photos, 'album deletion preserves all original photos');
      await capture('photos-after-album-delete');
    });
  } catch (error) {
    failure = error; throw error;
  } finally {
    const cleanup = [], restore = async action => { try { await action(); } catch (error) { cleanup.push(error); } };
    await restore(restoreUnlocked);
    await restore(() => load(original));
    await restore(() => page.evaluate(`(async()=>{const {deleteAsset}=await import('./phone-storage.js');
      for(const key of ['media:library-test-a','media:library-test-b'])await deleteAsset(key);})()`));
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      'media library fixture restoration failed');
  }
}
