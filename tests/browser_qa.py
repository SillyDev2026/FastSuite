"""Optional browser UI QA, uses mocked native commands, never runs Windows repairs."""
from pathlib import Path
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]
with sync_playwright() as p:
    browser=p.chromium.launch(executable_path='/usr/bin/chromium',args=['--no-sandbox'])
    page=browser.new_page(viewport={'width':1280,'height':800})
    errors=[]
    page.on('pageerror',lambda e:errors.append(str(e)))
    page.evaluate('''window.calls=[];window.handlers={};window.__TAURI__={event:{listen:async(name,handler)=>{window.handlers[name]=handler;return ()=>delete window.handlers[name]}},core:{invoke:async(name,args)=>{window.calls.push([name,args]);switch(name){case 'bootstrap':return {admin:true,version:'0.1.4',settings:{theme:'dark',compact:false},settings_error:null,measure_startup:true};case 'startup_ready':return 0;case 'update_config':return {repository:'test/FastSuite',current:'0.1.4',signed:true,portable_supported:true,executable_path:'D:/FastSuite/fastsuite.exe'};case 'check_release':return {current:'0.1.4',latest:'0.1.5',notes:'Mock release notes <not HTML>',available:true,installable:true,portable_installable:true,portable_message:'Mock portable available',message:'Mock installer available'};case 'install_release':if(args.expectedVersion!=='0.1.5'||!args.portable||!args.approved)throw Error('bad approval');return null;case 'open_command_prompt':if(!args.approved)throw Error('missing consent');return null;case 'load_settings':return {theme:'dark',compact:false};case 'list_drives':return [{DeviceID:'F:',VolumeName:'Test volume',FileSystem:'exFAT',Size:4000000000000,FreeSpace:1000000000000}];case 'write_settings':return null;case 'repair_settings':return {status:'healthy',detail:'Mock settings valid'};case 'run_action':if(args.action==='scan_drive'){window.handlers['diagnostic-progress']?.({payload:'Full read-only scan F: (1/1)'});window.handlers['diagnostic-output']?.({payload:'Mock live scan output'});await new Promise(r=>setTimeout(r,1800))}return {report:{note:'Mock output; no native command run',started:1,finished:2,steps:[{program:'mock',arguments:[],exit_code:0,output:'test result',stderr:''}]},saved_path:'mock report'};default:throw Error(name)}}}}''')
    def load(tab):
        html=(root/'ui/index.html').read_text().replace('<link rel="stylesheet" href="style.css">','').replace('<script defer src="app.js"></script>','')
        tab.set_content(html)
        tab.add_style_tag(content=(root/'ui/style.css').read_text())
        tab.add_script_tag(content=(root/'ui/app.js').read_text())
    load(page)
    page.get_by_text('Administrator',exact=True).wait_for()
    page.wait_for_function('window.calls.some(c=>c[0]==="startup_ready")')
    assert page.evaluate('window.calls.filter(c=>c[0]==="bootstrap").length')==1
    assert page.evaluate('window.calls.every(c=>["bootstrap","startup_ready"].includes(c[0]))')
    for w in [480,640,800,1024,1280,1920]:
        page.set_viewport_size({'width':w,'height':800})
        for name in ['Overview','Repair','Optimize','Storage','Monitor','Network','Gaming','Backup','Transfer','Files','Developer','Dev Update','Command Center','Roblox','Updates','Recovery','Settings']:
            page.locator(f'[data-page="{name}"]').click()
            if name=='Storage':page.get_by_text('F: · Test volume').wait_for()
            if name=='Dev Update':page.get_by_text('Latest release: v0.1.5').wait_for()
            assert page.evaluate('document.documentElement.scrollWidth <= innerWidth+1'), (w,name)
    page.locator('[data-page="Storage"]').click()
    page.get_by_text('F: · Test volume').wait_for()
    before=page.evaluate('window.calls.filter(c=>c[0]==="list_drives").length')
    page.locator('[data-page="Overview"]').click()
    page.locator('[data-page="Storage"]').click()
    page.get_by_text('F: · Test volume').wait_for()
    assert page.evaluate('window.calls.filter(c=>c[0]==="list_drives").length')==before
    page.get_by_role('button',name='Refresh drives').click()
    page.get_by_text('F: · Test volume').wait_for()
    assert page.evaluate('window.calls.filter(c=>c[0]==="list_drives").length')==before+1
    page.get_by_role('button',name='Quick check',exact=True).click()
    page.get_by_text('test result',exact=False).wait_for()
    assert page.evaluate('window.calls.filter(c=>c[0]==="run_action").at(-1)[1].action')=='quick_drive'
    page.get_by_role('button',name='Full scan',exact=True).click()
    page.locator('#status').get_by_text('Full read-only scan F: (1/1)').wait_for()
    page.locator('#output').get_by_text('Mock live scan output',exact=False).wait_for()
    page.locator('#elapsed').get_by_text('Elapsed: 1s',exact=False).wait_for()
    assert page.get_by_role('button',name='Quick check',exact=True).is_disabled()
    page.locator('[data-page="Overview"]').click()
    page.locator('[data-page="Storage"]').click()
    page.get_by_text('test result',exact=False).wait_for()
    page.get_by_role('button',name='Quick check',exact=True).wait_for()
    assert page.evaluate('window.calls.filter(c=>c[0]==="run_action").at(-1)[1].action')=='scan_drive'
    page.get_by_role('button',name='Review repair',exact=True).click()
    assert page.get_by_role('button',name='Run repair').is_disabled()
    page.get_by_role('button',name='Cancel',exact=True).click()
    assert page.evaluate('window.calls.filter(c=>c[0]==="run_action").length')==2
    page.get_by_role('button',name='Review repair',exact=True).click()
    page.locator('#backupCheck').check()
    page.get_by_role('button',name='Run repair').click()
    page.wait_for_function('window.calls.filter(c=>c[0]==="run_action").length===3')
    page.get_by_text('test result',exact=False).wait_for()
    assert page.evaluate('window.calls.filter(c=>c[0]==="run_action").at(-1)[1].backedUp')
    page.wait_for_function('!document.querySelector(".drive-actions button")?.disabled && !!document.querySelector(".drive-actions button")')
    page.locator('[data-page="Settings"]').click()
    page.get_by_label('Color theme').select_option('light')
    page.wait_for_function('document.documentElement.dataset.theme === "light"')
    page.locator('[data-page="Recovery"]').click()
    page.get_by_role('button',name='Recover settings').click()
    page.get_by_text('Mock settings valid').wait_for()
    page.locator('[data-page="Dev Update"]').click()
    page.get_by_text('Latest release: v0.1.5').wait_for()
    assert page.get_by_text('Mock release notes <not HTML>',exact=True).count()==1
    page.get_by_role('button',name='Update FastSuite in place',exact=True).click()
    page.get_by_role('button',name='Cancel update').click()
    assert page.evaluate('window.calls.filter(c=>c[0]==="install_release").length')==0
    page.get_by_role('button',name='Update FastSuite in place',exact=True).click()
    page.get_by_role('button',name='Install update',exact=True).click()
    page.wait_for_function('window.calls.filter(c=>c[0]==="install_release").length===1')
    assert page.evaluate('formatBytes(4000491503616)')=='4 TB'
    assert page.evaluate('formatBytes(3242017161216)')=='3.24 TB'
    assert page.evaluate('formatBytes(100000000)')=='100 MB'
    assert page.evaluate('formatBytes(null)')=='Unknown'
    page.locator('[data-page="Command Center"]').click()
    page.once('dialog',lambda d:d.dismiss())
    page.get_by_role('button',name='Open Command Prompt').click()
    assert page.evaluate('window.calls.filter(c=>c[0]==="open_command_prompt").length')==0
    page.once('dialog',lambda d:d.accept())
    page.get_by_role('button',name='Open Command Prompt').click()
    page.wait_for_function('window.calls.some(c=>c[0]==="open_command_prompt")')
    assert not errors,errors
    page.close()
    normal=browser.new_page()
    normal.evaluate('''window.calls=[];window.__TAURI__={core:{invoke:async(name)=>{window.calls.push(name);if(name==='bootstrap')return {admin:false,settings:{theme:'dark',compact:false},measure_startup:false};throw Error(name)}}}''')
    load(normal)
    normal.get_by_text('Standard user',exact=True).wait_for()
    normal.wait_for_timeout(100)
    assert normal.evaluate('window.calls')==['bootstrap']
    normal.close()
    preview=browser.new_page(viewport={'width':1280,'height':860})
    load(preview)
    preview.get_by_text('Browser preview',exact=True).wait_for()
    preview.screenshot(path=str(root.parent/'FastSuite-v0.1.4-preview.png'),full_page=True)
    browser.close()
print('PASS: 102 responsive page/width checks; single-IPC normal startup, optional startup marker, cached inventory, manual refresh, quick/full routing, elapsed progress, navigation during mock scan, repair cancellation and backup gate, settings and recovery mock flow, browser console, release check, portable update approval/cancellation, live command output, CMD consent, byte formatting.')
