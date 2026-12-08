const assert = require('node:assert/strict');
const { chromium } = require(process.env.PLAYWRIGHT_PATH || 'playwright');
const base = process.env.KUROCAT_TEST_URL || 'http://127.0.0.1:3418';
const fixture = {
  initial: [{id:8,skin:'ragdoll',visible:true,sizePercent:75}, {id:9,skin:'custom',visible:true,sizePercent:100}],
  catalog: [
    { id:'black', name:'Black', builtin:true, furColor:'#232323', accentColor:'#ffffff' },
    { id:'ragdoll', name:'Ragdoll', builtin:true, furColor:'#eeeeee', accentColor:'#aaaaaa' },
    { id:'custom', name:'Custom', builtin:false, furColor:'#ffaaff', accentColor:'#aaaaaa' },
  ],
};
async function mock(page, label, scope, profiles=fixture.initial, options={}) {
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  await page.addInitScript(({ label, scope, profiles, options, catalog }) => {
    let cb=0;
    const handlers=new Map(), events=new Map(), calls=[];
    const settings={language:'en-US',catBreed:options.mainSkin ?? 'black',scale:options.scale ?? 1,
      renderMode:options.mode ?? '2d',keyboardLayout:options.layout ?? '65',keyboardOrientation:'cat',
      tailKeyIds:[],showKeyBubbles:true,soundEnabled:false,privacyPasswordGuard:true};
    const state={scope,profiles,settings,privacy:!!options.privacy,fail:null,nextId:10};
    if (options.outfit) state.profiles[0].wardrobeLoadouts = {'2d:custom': {
      assetOwnerId:'custom', accessories: {headTop:null,face:null,neck:null,
        communitySlotMeta:{headTop:{id:'companion-owned', name:'Own gear',shortCode:'KCA-own'}}},
    }};
    const green = document.createElement('canvas');
    green.width = green.height = 24;
    const ctx = green.getContext('2d');
    ctx.fillStyle = '#00ff00';
    ctx.fillRect(0, 0, 24, 24);
    const texture = green.toDataURL();
    const accessories = {headTop:null,face:null,neck:null};
    const community = {headTop:{id:'community-main',name:'Desktop sticker',shortCode:'KCA-demo'}};
    if (options.community) accessories.communitySlotMeta = community;
    const wardrobe = {
      activeAccessories: accessories, activeAssetSkinId: 'main-only-sticker',
      importedSkins: options.wardrobe ? [{id:'custom',hasCustomParts2D:true,accessories,importedAt:1}] : [],
      importedAccessories: [],
    };
    window.testState=state; window.testCalls=calls;
    window.testEmit=(event,payload)=>{
      if(event==='kuro-privacy') state.privacy=payload;
      if(event==='kuro-menu-opened') { state.preview=null; state.scope=payload; }
      for (const id of events.get(event)??[]) handlers.get(id)?.({event,payload,id});
    };
    window.isTauri=true;
    window.__TAURI_INTERNALS__={
      metadata:{currentWindow:{label},currentWebview:{label}},
      transformCallback(fn){handlers.set(++cb,fn);return cb;},
      unregisterCallback(id){handlers.delete(id);},
      async invoke(cmd,args){
        calls.push({cmd,args});
        switch(cmd){
          case 'plugin:event|listen': events.set(args.event,[...(events.get(args.event)??[]),args.handler]); return args.handler;
          case 'get_settings': return structuredClone(state.settings);
          case 'get_cats': return catalog;
          case 'get_wardrobe_state': return options.wardrobe ? wardrobe : null;
          case 'get_wardrobe_skin_assets':
            return args.id==='custom'
              ? {customParts2D:{head:{part:'head',sourceDataUrl:texture,croppedDataUrl:texture,
                  offsetX:0,offsetY:0,scale:1,rotationDeg:0,flipX:false}}}
              : {};
          case 'get_companion_profiles': return structuredClone(state.profiles);
          case 'get_companion_interaction': return {profile:structuredClone(state.profiles[0]),privacy:state.privacy};
          case 'get_menu_companion_id': return state.scope;
          case 'preview_companion_scale':
            if(state.scope!==args.id) throw new Error('wrong menu scope');
            state.preview=args.scale==null?null:{id:args.id,scale:args.scale};
            return null;
          case 'close_context_menu': state.preview=null; state.scope=null; return null;
          case 'change_companion': {
            if(state.fail===args.action){state.fail=null;throw new Error('injected window operation failure');}
            if(args.action==='add') state.profiles.push({id:state.nextId++,skin:'ragdoll',visible:true,sizePercent:100});
            else if(args.action==='remove') state.profiles=state.profiles.filter(x=>x.id!==args.id);
            else if(args.action==='set'){
              const p=state.profiles.find(x=>x.id===args.id);
              for(const k of ['skin','sizePercent','visible','keyboardLayout','renderMode','collarColor']) if(args[k]!==undefined) p[k]=args[k];
              if(args.nameTag) (p.catNameTags??={})[args.nameTag.skin]=args.nameTag.entry;
              if('sizePercent' in args) state.preview=null;
            }
            return structuredClone(state.profiles);
          }
          case 'update_settings': state.settings={...state.settings,...args.patch};return state.settings;
          case 'get_fishing_state': return state.scope === 8
            ? {fishingCasts:8,caughtCount:1,active:false,treatBag:{chicken:1}}
            : {fishingCasts:3,caughtCount:0,active:false};
          case 'get_knitting_state': return {totalSeconds:state.scope === 8 ? 300 : 10};
          case 'get_pet_runtime_status': return {visible:true,pausedGuard:false,companionsSupported:true};
          case 'get_display_selector_state': return {supported:false,displays:[]};
          case 'get_admin_status': return {supported:false,elevated:false};
          case 'get_app_version': return '5.1.8';
          case 'get_pause_hotkey_status': return 'active';
          case 'get_resolved_locale': return 'en-US';
          case 'start_companion_drag': return new Promise(resolve=>window.endMockDrag=resolve);
          case 'start_pet_drag': return true;
          default: return null;
        }
      },
    };
  },{label,scope,profiles,options,catalog:fixture.catalog});
  return errors;
}
const eq=(a,b)=>assert.equal(a,b);
async function until(page, predicate, arg){ await page.waitForFunction(predicate,arg,{timeout:8000}); }
async function click(page,selector){await page.locator(selector).evaluate(el=>el.click());}
async function menuChecks(browser){
  const p=await browser.newPage({viewport:{width:365,height:690}});
  const errors=await mock(p,'menu',8);
  await p.goto(base+'/menu.html');
  await until(p,()=>!document.querySelector('#context-menu').inert && !document.querySelector('#companion-quick-add').disabled);
  eq(await p.locator('#context-menu > :first-child').getAttribute('class'),'menu-header-row');
  eq(await p.locator('#companion-menu-scope, [data-i18n="menu.companion_note"]').count(),0);
  const quick = p.locator('#companion-quick-actions');
  assert(await quick.evaluate(e=>e.matches('.tab-panel[data-tab-panel=appearance] > .menu-card')));
  assert(await quick.locator('#companion-quick-remove').evaluate(e=>e.matches('.menu-item.danger')));
  assert(await quick.locator('#companion-quick-error').isHidden());
  assert(await quick.locator('#companion-unavailable').isHidden());
  assert(!(await p.locator('#inline-wardrobe-strip').evaluate(x=>x.inert)));
  eq(await p.locator('#scale-slider').getAttribute('min'),'20');
  eq(await p.locator('#scale-slider').getAttribute('step'),'1');
  await p.locator('#scale-slider').evaluate(el=>{el.value='83';el.dispatchEvent(new Event('input'));});
  await until(p,()=>testCalls.some(x=>x.cmd==='preview_companion_scale'&&x.args.id===8&&x.args.scale===.83));
  eq(await p.evaluate(()=>testState.profiles[0].sizePercent),75);
  await p.locator('#scale-slider').dispatchEvent('change');
  await until(p,()=>testState.profiles[0].sizePercent===83 && !document.querySelector('#scale-slider').disabled);
  for (const [selector,key,value] of [
    ['[data-kblayout="108"]','keyboardLayout','108'],['[data-rendermode="3d"]','renderMode','3d'],['[data-breed="custom"]','skin','custom']
  ]) {
    await click(p,selector);
    await until(p,([k,v])=>testState.profiles[0][k]===v&&!document.querySelector('#scale-slider').disabled,[key,value]);
  }
  eq(await p.evaluate(()=>testState.settings.keyboardLayout),'65');
  eq(await p.evaluate(()=>testCalls.filter(x=>x.cmd==='update_settings').length),0);
  eq(await p.evaluate(()=>testState.profiles[1].sizePercent),100);
  // Simulate a reload getting exactly what it previously saved.
  const q=await browser.newPage();
  await mock(q,'menu',8,await p.evaluate(()=>testState.profiles));
  await q.goto(base+'/menu.html');
  await until(q,()=>!document.querySelector('#context-menu').inert);
  eq(await q.locator('#scale-slider').inputValue(),'83');
  assert(await q.locator('[data-kblayout="108"]').evaluate(e=>e.classList.contains('active')));
  assert(await q.locator('[data-rendermode="3d"]').evaluate(e=>e.classList.contains('active')));
  await q.close();
  // Use the same skin for both companions, so a skin-key-only fix cannot pass.
  await p.evaluate(()=>{
    testState.profiles[1].skin='custom';
    const e=document.querySelector('#nametag-input');
    e.value='Only A';
    e.dispatchEvent(new Event('input'));
    testEmit('kuro-menu-opened',9);
  });
  await until(p,()=>testState.profiles[0].catNameTags?.custom?.name==='Only A' && !document.querySelector('#context-menu').inert);
  eq(await p.evaluate(()=>testState.profiles[1].catNameTags?.custom?.name),undefined);
  eq(await p.evaluate(()=>testState.profiles[0].collarColor),'red');
  eq(await p.evaluate(()=>testState.settings.collarColor),undefined);
  eq(await p.evaluate(()=>testCalls.filter(x=>x.cmd==='update_settings').length),0);
  await p.evaluate(()=>testEmit('kuro-menu-opened',8));
  await until(p,()=>!document.querySelector('#context-menu').inert&&document.querySelector('#nametag-input').value==='Only A');
  await click(p,'[data-tagmat="gold"]');
  await until(p,()=>testState.profiles[0].catNameTags.custom.material==='gold');
  await p.locator('#nametag-enabled').evaluate(e=>{e.checked=false;e.dispatchEvent(new Event('change'));});
  await until(p,()=>testState.profiles[0].catNameTags.custom.hidden);
  await click(p,'#nametag-clear-btn');
  await until(p,()=>testState.profiles[0].catNameTags.custom.name==='');
  eq(await p.evaluate(()=>testState.profiles[1].catNameTags),undefined);

  await p.locator('#scale-slider').evaluate(e=>{e.value='92';e.dispatchEvent(new Event('input'));});
  await until(p,()=>testState.preview?.scale===.92);
  await p.evaluate(()=>testEmit('kuro-menu-opened',9));
  await until(p,()=>!document.querySelector('#context-menu').inert);
  eq(await p.evaluate(()=>testState.preview),null);
  eq(await p.evaluate(()=>testState.profiles[0].sizePercent),83);
  eq(await p.evaluate(()=>testState.profiles[1].sizePercent),100);
  eq(await p.evaluate(()=>testCalls.filter(x=>x.cmd==='preview_companion_scale'&&x.args.scale===.83).length),1);
  await p.evaluate(()=>testEmit('kuro-menu-opened',8));
  await until(p,()=>!document.querySelector('#context-menu').inert);
  await p.locator('#scale-slider').evaluate(e=>{e.value='92';e.dispatchEvent(new Event('input'));});
  await p.locator('#scale-slider').dispatchEvent('pointercancel');
  await until(p,()=>testState.preview===null);
  eq(await p.locator('#scale-slider').inputValue(),'83');
  // The same settings menu owns global opacity and non-destructive cancel.
  await p.locator('#opacity-slider').evaluate(e=>{e.value='57';e.dispatchEvent(new Event('input'));});
  await until(p,()=>testCalls.some(x=>x.cmd==='preview_opacity'&&x.args.opacity===.57));
  await p.locator('#opacity-slider').dispatchEvent('pointercancel');
  await until(p,()=>testCalls.some(x=>x.cmd==='preview_opacity'&&x.args.opacity===null));
  assert(!(await p.evaluate(()=>testCalls.some(x=>x.cmd==='update_settings'&&x.args.patch.opacity===.57))));
  await p.locator('#opacity-slider').evaluate(e=>{e.value='63';e.dispatchEvent(new Event('input'));});
  await p.locator('#opacity-slider').dispatchEvent('change');
  await until(p,()=>testState.settings.opacity===.63);
  // System removal must require a second click and leave the profile alone on Cancel.
  await p.locator('[data-tab=system]').click();
  const removeBefore=await p.evaluate(()=>testCalls.filter(x=>x.cmd==='change_companion'&&x.args.action==='remove').length);
  await p.locator('#companion-remove-9').click();
  await p.locator('#companion-cancel-9').click();
  eq(await p.evaluate(()=>testCalls.filter(x=>x.cmd==='change_companion'&&x.args.action==='remove').length),removeBefore);
  await p.locator('[data-tab=appearance]').click();
  await click(p,'#btn-tile-fishing');
  await until(p,()=>testCalls.some(x=>x.cmd==='fishing_command_from_menu'&&x.args.companionId===8&&x.args.cmd.action==='start'));
  await click(p,'[data-action="open-tail-picker"]');
  await until(p,()=>testCalls.some(x=>x.cmd==='open_tail_picker_from_menu'&&x.args.companionId===8));
  await p.evaluate(()=>{testState.fail='add';});
  await p.locator('#companion-quick-add').click();
  await until(p,()=>document.querySelector('#companion-quick-error').textContent.includes('injected'));
  eq(await p.evaluate(()=>testState.profiles.length),2);
  await p.locator('#companion-quick-add').click();
  await until(p,()=>testState.profiles.length===3&&document.querySelector('#companion-quick-add').disabled);
  await p.locator('#companion-quick-remove').click();
  await until(p,()=>!document.querySelector('#companion-quick-cancel').classList.contains('hidden'));
  eq(await p.evaluate(()=>testState.profiles.length),3);
  await p.locator('#companion-quick-cancel').click();
  eq(await p.evaluate(()=>testState.profiles.length),3);
  await p.evaluate(()=>{testState.fail='remove';});
  await p.locator('#companion-quick-remove').click(); await p.locator('#companion-quick-remove').click();
  await until(p,()=>document.querySelector('#companion-quick-error').textContent.includes('injected'));
  eq(await p.evaluate(()=>testState.profiles.length),3);
  await p.locator('#companion-quick-remove').click(); await p.locator('#companion-quick-remove').click();
  await until(p,()=>!testState.profiles.some(x=>x.id===8));
  eq(await p.evaluate(()=>testState.profiles[0].id),9);
  await p.evaluate(()=>{testState.scope=null;testEmit('kuro-menu-opened',null);});
  await until(p,()=>document.querySelector('#companion-quick-remove').classList.contains('hidden')&&!document.querySelector('#context-menu').inert);
  assert(await p.locator('#companion-quick-remove').isHidden());
  await p.evaluate(()=>testEmit('kuro-menu-opened',999));
  await until(p,()=>!document.querySelector('#context-menu').inert && document.querySelector('#companion-unavailable').textContent.length>0);
  assert(await p.locator('#companion-unavailable').isVisible());
  assert(await p.locator('#companion-quick-remove').isHidden());
  assert.deepEqual(errors,[]);
  console.log('PASS menu: 83% preview/commit/reopen, per-cat layout/renderer/skin, add cap, delete confirmation/cancel, and mocked errors/retries');
  await p.close();
}
async function renderChecks(browser){
  const width=449,height=378, scale=.83, viewport={width,height};
  const pair=await Promise.all(Array.from({length:4},()=>browser.newPage({viewport})));
  const [main,other,third,fourth]=pair;
  const errors=[
    await mock(main,'main',null,[],{layout:'108',scale}),
    await mock(other,'companion-cat-8',null,[{id:8,skin:'black',visible:true,sizePercent:83,keyboardLayout:'108',renderMode:'2d'}],{privacy:true}),
    await mock(third,'companion-cat-9',null,[{id:9,skin:'black',visible:true,sizePercent:83,keyboardLayout:'108',renderMode:'2d'}]),
    await mock(fourth,'companion-cat-10',null,[{id:10,skin:'black',visible:true,sizePercent:83,keyboardLayout:'108',renderMode:'2d'}]),
  ];
  const frame=async(p)=>p.locator('#pet-canvas').evaluate(c=>[c.width,c.height,c.getContext('2d').getImageData(Math.floor(c.width/2),Math.floor(c.height/2),1,1).data.length]);
  for (const p of pair){
    await p.goto(base+'/index.html');
    await until(p,()=>testCalls.some(x=>x.args?.event==='kuro-input'));
    await until(p,()=>{const c=document.querySelector('#pet-canvas');return c.width>0&&getComputedStyle(c).display!=='none'&&c.getContext('2d').getImageData(c.width/2,c.height/2,1,1).data[3]>0;});
  }
  assert.deepEqual(await frame(main),await frame(other));
  for(const p of pair){
    await until(p,()=>testCalls.some(x=>x.args?.event==='kuro-opacity-preview'));
    await p.evaluate(()=>testEmit('kuro-opacity-preview',.45));
    await until(p,()=>document.querySelector('#pet-canvas').style.opacity==='0.45');
    await p.evaluate(()=>testEmit('kuro-opacity-preview',null));
    await until(p,()=>document.querySelector('#pet-canvas').style.opacity==='1');
    await p.evaluate(()=>{testState.settings.opacity=.63;testEmit('kuro-settings',testState.settings);});
    await until(p,()=>document.querySelector('#pet-canvas').style.opacity==='0.63');
  }
  await until(main,()=>testCalls.some(x=>x.args?.event==='kuro-native-tap'));
  await until(other,()=>testCalls.some(x=>x.args?.event==='kuro-companion-native-tap'));
  assert(!(await other.evaluate(()=>testCalls.some(x=>x.args?.event==='kuro-native-tap'))));
  assert(!(await main.evaluate(()=>testCalls.some(x=>x.args?.event==='kuro-companion-native-tap'))));
  for(const p of pair) await p.evaluate(()=>{
    testEmit('kuro-privacy',false);
    testEmit('kuro-input',{kind:'keyDown',vk:65,scan:0,repeat:false});
    testEmit('kuro-input',{kind:'keyUp',vk:65,scan:0});
    testEmit('kuro-input',{kind:'mouseMove',x:300,y:150,nx:.7,ny:.4});
    testEmit('kuro-input',{kind:'mouseWheel',delta:120});
    document.querySelector('#pet-canvas').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true,clientX:180,clientY:175}));
  });
  await until(main,()=>testCalls.some(x=>x.cmd==='open_context_menu'));
  await until(other,()=>testCalls.some(x=>x.cmd==='open_companion_context_menu'));
  await other.evaluate(()=>testEmit('kuro-companion-profile',{...testState.profiles[0],renderMode:'3d'}));
  await until(other,()=>{const c=document.querySelector('#pet-canvas-3d');return c&&getComputedStyle(c).display!=='none'&&c.width>0;});
  await other.evaluate(()=>testEmit('kuro-companion-profile',{...testState.profiles[0],renderMode:'2d'}));
  await until(other,()=>getComputedStyle(document.querySelector('#pet-canvas')).display!=='none');
  assert(!(await other.evaluate(()=>testCalls.some(x=>x.cmd==='update_settings'||x.cmd==='start_pet_drag'||x.cmd==='save_window_pos'))));
  for(const e of errors) assert.deepEqual(e,[]);
  console.log('PASS shared entry: main and companion render 108-key 2D at 83%, companion opens scoped menu and switches 2D/3D without main writes');
  for(const p of pair) await p.close();
}
async function wardrobeChecks(browser){
  const options={viewport:{width:480,height:480}};
  const main=await browser.newPage(options);
  const companion=await browser.newPage(options);
  const errors=[
    await mock(main,'main',null,[],{wardrobe:true}),
    await mock(companion,'companion-cat-8',null,
      [{id:8,skin:'custom',visible:true,sizePercent:100,renderMode:'2d'}],{wardrobe:true})
  ];
  const greenPixels=()=>{
    const c=document.querySelector('#pet-canvas');
    if (!c.width||!c.height) return false;
    const rgba=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
    let n=0;
    for(let i=0;i<rgba.length;i+=4)
      if(rgba[i]<20 && rgba[i+1]>240 && rgba[i+2]<20 && rgba[i+3]>240) n++;
    return n>100;
  };
  await Promise.all([main.goto(base+'/index.html'),companion.goto(base+'/index.html')]);
  await until(main,()=>testCalls.some(x=>x.cmd==='get_wardrobe_skin_assets'&&x.args.id==='main-only-sticker'));
  await until(companion,greenPixels);
  assert(!(await main.evaluate(greenPixels)));
  assert(!(await main.evaluate(()=>testCalls.some(x=>x.cmd==='get_wardrobe_skin_assets'&&x.args.id==='custom'))));
  assert(!(await companion.evaluate(()=>testCalls.some(x=>x.cmd==='get_wardrobe_skin_assets'&&x.args.id==='main-only-sticker'))));
  await companion.reload();
  await until(companion,greenPixels);
  assert(!(await companion.evaluate(()=>testCalls.some(x=>x.cmd==='update_settings'||x.cmd==='import_wardrobe_skin'))));
  for(const e of errors) assert.deepEqual(e,[]);
  console.log('PASS imported wardrobe texture draws on the selected companion after reload, without inheriting the main asset');
  await Promise.all([main.close(),companion.close()]);
}

async function communityIsolationChecks(browser){
  const main=await browser.newPage();
  const companion=await browser.newPage();
  const cats=[{id:8,skin:'custom',visible:true,sizePercent:100,renderMode:'2d'}];
  const state={wardrobe:true,community:true,mainSkin:'custom'};
  const errors=[await mock(main,'main',null,cats,state),await mock(companion,'companion-cat-8',null,cats,state)];
  await Promise.all([main.goto(base+'/index.html'),companion.goto(base+'/index.html')]);
  await until(main,()=>testCalls.some(x=>x.cmd==='get_wardrobe_accessory_spec'&&x.args.id==='community-main'));
  for(let i=0;i<2;i++){
    await until(companion,()=>testCalls.some(x=>x.cmd==='get_wardrobe_skin_assets'&&x.args.id==='custom'));
    await until(companion,()=>testCalls.some(x=>x.cmd==='plugin:event|listen'&&x.args.event==='kuro-wardrobe'));
    const calls=await companion.evaluate(()=>testCalls.map(x=>x.cmd));
    for(const cmd of ['get_wardrobe_accessory_spec','sync_fishing_state','sync_knitting_state']){
      assert(!calls.includes(cmd),`Companion unexpectedly called ${cmd}`);
    }
    if(i===0) await companion.reload();
  }
  for(const e of errors) assert.deepEqual(e,[]);
  await until(companion,()=>testCalls.some(x=>x.cmd==='get_fishing_state')&&testCalls.some(x=>x.cmd==='get_knitting_state'));
  const owned=await browser.newPage();
  await mock(owned,'companion-cat-8',null,cats,{...state,outfit:true});
  await owned.goto(base+'/index.html');
  await until(owned,()=>testCalls.some(x=>x.cmd==='get_wardrobe_accessory_spec'&&x.args.id==='companion-owned'));
  await owned.reload();
  await until(owned,()=>testCalls.some(x=>x.cmd==='get_wardrobe_accessory_spec'&&x.args.id==='companion-owned'));
  assert(!(await owned.evaluate(()=>testCalls.some(x=>x.cmd==='get_wardrobe_accessory_spec'&&x.args.id==='community-main'))));
  await owned.close();
  console.log('PASS same-skin companion isolates its equipment, reloads its own outfit and reads gameplay state for its own window');
  await Promise.all([main.close(),companion.close()]);
}

(async()=>{
  const path=process.env.CHROMIUM_PATH;
  const executable=process.env.CHROMIUM_EXECUTABLE;
  let config={headless:true};
  if(executable){
    config={...config,executablePath:executable,args:['--no-sandbox','--enable-unsafe-swiftshader','--use-angle=swiftshader']};
  } else if(path){
    const packed=require(path).default;
    config={...config,executablePath:await packed.executablePath(),args:packed.args};
  }
  const browser=await chromium.launch(config);
  try{await menuChecks(browser);await renderChecks(browser);await wardrobeChecks(browser);await communityIsolationChecks(browser);} finally{await browser.close();}
})().catch(e=>{console.error(e);process.exit(1);});
