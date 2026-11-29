import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import test from 'node:test';
import {createDisplayObservation} from '../crates/phone-browser/wwwroot/display-environment.js';
import {observeEnvironment} from '../crates/phone-browser/wwwroot/environment.js';

test('the installed app manifest permits both axes for route-specific orientation', async () => {
  const documentUrl = new URL('../crates/phone-browser/wwwroot/index.html', import.meta.url);
  const document = await readFile(documentUrl, 'utf8');
  const link = [...document.matchAll(/<link\b[^>]*>/gi)]
    .find(([tag]) => /\brel\s*=\s*(['"])manifest\1/i.test(tag));
  const href = link?.[0].match(/\bhref\s*=\s*(['"])(.*?)\1/i)?.[2];
  assert.ok(href, 'the installed app must use the manifest linked by its entry document');
  const manifest = JSON.parse(await readFile(new URL(href, documentUrl), 'utf8'));
  // A global axis lock prevents the host from reporting landscape before the
  // SDK can lay out Photos or transform a portrait-only Start/Panorama route.
  assert.equal(manifest.orientation, 'any',
    'installed windows must allow portrait and both landscape directions; the SDK owns route policy');
});

test('portrait-native display angles identify physical steering edges independently of primary labels', () => {
  const orientation = {type:'portrait-primary', angle:0};
  const platform = {navigator:{userAgentData:{mobile:true, platform:'Android'}}, screen:{orientation}};
  const read = createDisplayObservation(platform);
  for (const [type, angle, expected] of [
    ['portrait-primary',0,'portrait'], ['landscape-secondary',90,'landscape_right'],
    ['landscape-primary',270,'landscape_left'], ['portrait-secondary',180,'portrait_flipped'],
  ]) {
    Object.assign(orientation,{type,angle});
    assert.deepEqual(read(),{display_orientation:expected,display_is_handheld:true});
  }
});

test('landscape-native screens require an observed portrait reference and never invent a side', () => {
  for (const reference of [90,270]) {
    const orientation = {type:'landscape-primary',angle:0};
    const platform = {navigator:{userAgentData:{mobile:false,platform:'Android'}},screen:{orientation}};
    const read = createDisplayObservation(platform);
    assert.equal(read().display_orientation,null);
    Object.assign(orientation,{type:'portrait-primary',angle:reference});
    assert.equal(read().display_orientation,'portrait');
    Object.assign(orientation,{type:'landscape-primary',angle:0});
    assert.equal(read().display_orientation,reference === 90 ? 'landscape_left' : 'landscape_right');
    Object.assign(orientation,{type:'landscape-secondary',angle:180});
    assert.equal(read().display_orientation,reference === 90 ? 'landscape_right' : 'landscape_left');
    platform.screen = {orientation:{type:'landscape-primary',angle:0}};
    assert.equal(read().display_orientation,null,'a different display cannot inherit calibration');
  }
});

test('legacy iOS reports clockwise and counterclockwise edges without viewport guesses', () => {
  const platform = {navigator:{userAgent:'Mozilla/5.0 (iPhone; CPU iPhone OS 16_0 like Mac OS X)'},orientation:-90};
  const read = createDisplayObservation(platform);
  assert.deepEqual(read(),{display_orientation:'landscape_left',display_is_handheld:true});
  platform.orientation=90;assert.equal(read().display_orientation,'landscape_right');
  platform.orientation=180;assert.equal(read().display_orientation,'portrait_flipped');
  platform.orientation=0;assert.equal(read().display_orientation,'portrait');
  platform.orientation=NaN;assert.equal(read().display_orientation,null);
  platform.navigator={};platform.orientation=90;
  assert.deepEqual(read(),{display_orientation:null,display_is_handheld:null});
});

test('unsupported geometry stays unknown and a desktop UA-CH report remains distinct from width', () => {
  for (const orientation of [undefined,{type:'landscape-primary'},{type:'landscape-primary',angle:45},
    {type:'landscape-primary',angle:Infinity},{type:'unknown',angle:90}]) {
    assert.deepEqual(createDisplayObservation({navigator:{},screen:{orientation},innerWidth:1600,innerHeight:400})(),
      {display_orientation:null,display_is_handheld:null});
  }
  assert.equal(createDisplayObservation({navigator:{userAgentData:{mobile:false,platform:'Windows'}},innerWidth:320})().display_is_handheld,false);
  assert.equal(createDisplayObservation({navigator:{userAgentData:{mobile:false}},innerWidth:1200})().display_is_handheld,null);
});

test('orientation and resize notifications publish current facts once and cleanup retires listeners', async () => {
  const platform = new EventTarget();
  platform.navigator={userAgentData:{mobile:true,platform:'Android'}};
  platform.screen={orientation:Object.assign(new EventTarget(),{type:'portrait-primary',angle:0})};
  const states=[];
  const stop=observeEnvironment({setEnvironment:json=>states.push(JSON.parse(json))},platform);
  await new Promise(resolve=>setImmediate(resolve));
  assert.equal(states.at(-1).display_orientation,'portrait');
  Object.assign(platform.screen.orientation,{type:'landscape-primary',angle:90});
  platform.screen.orientation.dispatchEvent(new Event('change'));
  assert.equal(states.at(-1).display_orientation,'landscape_right');
  const count=states.length;
  platform.dispatchEvent(new Event('resize'));
  platform.dispatchEvent(new Event('orientationchange'));
  assert.equal(states.length,count,'duplicate host events do not rerender');
  Object.assign(platform.screen.orientation,{type:'landscape-secondary',angle:270});
  platform.dispatchEvent(new Event('resize'));
  assert.equal(states.at(-1).display_orientation,'landscape_left');
  stop();
  const stopped=states.length;
  Object.assign(platform.screen.orientation,{type:'portrait-primary',angle:0});
  platform.screen.orientation.dispatchEvent(new Event('change'));
  platform.dispatchEvent(new Event('resize'));
  assert.equal(states.length,stopped);
});
