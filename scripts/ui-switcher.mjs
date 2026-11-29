import assert from "node:assert/strict";

// Fixtures supply apps; every gesture, cancellation and card activation uses
// trusted native pointer input against the same shell as the published app.
export async function verifySwitcher(ctx) {
  const {page,check,state,snapshot,until,capture,control,centre,clickName,isRoute}=ctx;
  const original=await state(), touchPoints=await page.evaluate("navigator.maxTouchPoints");
  const fixture=structuredClone(original);
  Object.assign(fixture.settings,{lock_timeout:0,reduced_motion:true,live_tiles:false,
    battery_saver:false,high_contrast:false,dark:true,text_scale:1});
  fixture.alarms=[];fixture.events=[];
  fixture.installed=[...new Set([...fixture.installed,"Calculator","Settings"])];
  const named=(view,name)=>view.elements.find(element=>element.name===name);
  const frame=()=>page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const send=async(method,args)=>{
    const result=await page.send(method,args);assert(!result?.error,`${method}: ${JSON.stringify(result)}`);
  };
  let active=false;
  const touch=async(type,points=[])=>{
    await send("Input.dispatchTouchEvent",{type,touchPoints:points.map(([x,y],id)=>({x,y,id,radiusX:3,radiusY:3,force:1}))});
    active=type==="touchStart"||type==="touchMove";await frame();
  };
  const open=async()=>{
    const [x,y]=centre(await control(e=>e.name==="HardwareBack","hardware Back"));
    await send("Input.dispatchMouseEvent",{type:"mousePressed",x,y,button:"right",buttons:2,clickCount:1,pointerType:"mouse"});
    await send("Input.dispatchMouseEvent",{type:"mouseReleased",x,y,button:"right",buttons:0,clickCount:1,pointerType:"mouse"});
    await control(e=>e.name==="AppSwitcher","native recents");await frame();
  };
  const load=async()=>{
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);await isRoute("Start");
    await page.evaluate('phoneApp.openApp("Calculator")');await isRoute({App:"Calculator"});await frame();
    await page.evaluate('phoneApp.openApp("Settings")');await isRoute({App:"Settings"});await frame();await open();
  };
  const settings=()=>control(e=>e.name==="AppResume-phone.settings","Settings preview");
  const keys=async()=>(await snapshot()).elements.filter(e=>e.name?.startsWith("AppCard-")).map(e=>e.name).sort();
  const swipe=async(dx,dy,name="AppResume-phone.settings")=>{
    const [x,y]=centre(await control(e=>e.name===name,name));await touch("touchStart",[[x,y]]);
    for(let step=1;step<=6;step++)await touch("touchMove",[[x+dx*step/6,y+dy*step/6]]);
    await touch("touchEnd");
  };
  let failure;
  try {
    await send("Emulation.setTouchEmulationEnabled",{enabled:true,maxTouchPoints:2});
    await check("Metro recents centers full-screen previews with lower captions and a unique Start card",async()=>{
      await load();const view=await snapshot();
      const screen=named(view,"PhoneScreen"),scroll=named(view,"AppSwitcherScroll"),preview=await settings();
      const caption=named(view,"AppCaption-phone.settings"),close=named(view,"AppClose-phone.settings");
      assert(Math.abs(preview.x+preview.width/2-(scroll.x+scroll.width/2))<1,"the current app begins centered");
      assert(Math.abs(preview.width/preview.height-screen.width/screen.height)<0.01,"preview preserves the complete phone aspect ratio");
      assert(caption.y>=preview.y+preview.height,"app icon and caption belong below the preview");
      assert(close.y+close.height<=preview.y,"close occupies its own upper corner target");
      assert.equal(view.elements.filter(e=>e.name==="AppCard-Start").length,1);
      assert(!named(view,"AppClose-Start"),"Start cannot be closed");
      await capture("metro-recents-centered-current-app");
    });
    await check("recent-card cancellation, short and upward strokes preserve apps and horizontal scrolling",async()=>{
      await load();const before=await keys(),document=await state();
      const [x,y]=centre(await settings()),card=named(await snapshot(),"AppCard-phone.settings");
      await touch("touchStart",[[x,y]]);await touch("touchMove",[[x,y+80]]);
      assert(named(await snapshot(),"AppCard-phone.settings").y>card.y+50,"held native card follows the finger");
      assert.deepEqual(await state(),document);await capture("metro-recents-held-downward-card");
      await touch("touchCancel");
      await until(async()=>Math.abs(named(await snapshot(),"AppCard-phone.settings").y-card.y)<0.6,"cancel restores card geometry");
      await swipe(0,-100);await swipe(0,16);
      assert.deepEqual(await keys(),before,"upward and short strokes do not dismiss");await isRoute({App:"Settings"});
      // Cross the native nearest-card midpoint after touch slop; a shorter
      // stroke can correctly settle back to the current card.
      const offset=named(await snapshot(),"AppSwitcherScroll").scrollOffset.x;await swipe(160,4);
      await until(async()=>named(await snapshot(),"AppSwitcherScroll").scrollOffset.x<offset-30,"horizontal touch pages the native scroller");
      assert.deepEqual(await keys(),before);assert.deepEqual(await state(),document);
      await capture("metro-recents-horizontal-native-paging");
    });
    await check("two-finger takeover cancels a held card without closing or activating it",async()=>{
      await load();const before=await keys(),[x,y]=centre(await settings());
      const resting=named(await snapshot(),"AppCard-phone.settings");
      await touch("touchStart",[[x,y]]);await touch("touchMove",[[x,y+70]]);
      await touch("touchStart",[[x,y+70],[x+22,y]]);
      await touch("touchMove",[[x,y+120],[x+22,y+100]]);await touch("touchEnd");
      assert.deepEqual(await keys(),before);
      await until(async()=>Math.abs(named(await snapshot(),"AppCard-phone.settings").y-resting.y)<0.6,"second touch restores held card");
      await isRoute({App:"Settings"});
    });
    await check("downward recents release closes only its app and Start restores shell navigation",async()=>{
      await load();const document=await state();await swipe(0,110);
      await until(async()=>!named(await snapshot(),"AppCard-phone.settings"),"completed touch closes Settings");
      assert(named(await snapshot(),"AppCard-phone.calculator"),"another application stays open");await isRoute("Start");
      assert(named(await snapshot(),"AppSwitcher"),"closing a foreground app retains recents");
      await capture("metro-recents-native-swipe-dismissed");await clickName("AppResume-Start");
      await until(async()=>!named(await snapshot(),"AppSwitcher"),"Start dismisses recents");await isRoute("Start");await open();
      assert(!named(await snapshot(),"AppCard-phone.settings"));assert(named(await snapshot(),"AppCard-phone.calculator"));
      await swipe(0,100,"AppResume-Start");await swipe(0,-100,"AppResume-Start");
      assert(named(await snapshot(),"AppSwitcher"),"vertical Start strokes neither close nor activate the card");
      assert.equal((await keys()).filter(key=>key==="AppCard-Start").length,1);
      assert.deepEqual(await state(),document,"recents navigation preserves saved app data");
    });
  } catch(error) {failure=error;await capture("metro-recents-failure").catch(()=>{});throw error;}
  finally {
    const cleanup=[];const restore=async(action)=>{try{await action();}catch(error){cleanup.push(error);}};
    if(active)await restore(()=>touch("touchCancel"));
    await restore(()=>send("Emulation.setTouchEmulationEnabled",{enabled:touchPoints>0,...(touchPoints>0?{maxTouchPoints:touchPoints}:{})}));
    await restore(async()=>{await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(original))})`);await isRoute("Start");});
    if(cleanup.length)throw new AggregateError(failure?[failure,...cleanup]:cleanup,"recents fixture restoration failed");
  }
}
