"""Run from the project root after 'npm run build' and 'sh test/fixtures.sh'."""
from pathlib import Path
from shutil import which
from playwright.sync_api import sync_playwright

with sync_playwright() as pw:
    b = pw.chromium.launch(executable_path=which('chromium'))
    p = b.new_page(locale='ja-JP',viewport={'width': 1360, 'height': 930})
    errors = []
    p.on('pageerror', lambda e: errors.append(str(e)))
    p.on('console', lambda e: print(e.type, e.text[:220]) if e.type in ['warning','error'] else None)
    p.on('dialog', lambda d:d.accept())
    p.add_init_script('''
      window.instances=[]
      window.Audio=class extends Audio{
        constructor(...args){super(...args);instances.push(this)}
      }
      window.AudioContext=class extends AudioContext{
       constructor(){super();window.audioContext=this}
      }
    ''')
    p.route('https://mimi.test/',lambda r:r.fulfill(path='dist/Mimi.html',content_type='text/html'))
    p.goto('https://mimi.test/')
    p.set_default_timeout(6000)
    p.wait_for_function('document.querySelectorAll(".title small")[1]?.textContent.includes("Stereo")')
    first=p.locator('article').first
    second=p.locator('article').nth(1)
    el=first.locator
    def btn(name):
        el(name).first.click()
    def wait(s):
        p.wait_for_function(s)
    p.screenshot(path='/tmp/mimi-default.png',full_page=True)
    btn('.eq')
    el('.eqbar select').select_option('2')
    p.click('#all')
    wait('instances[0].currentTime>.2 && instances[1].currentTime>.2')
    p.evaluate('instances[0].currentTime=12;instances[1].currentTime=9')
    p.wait_for_timeout(240)
    p.screenshot(path='/tmp/mimi-eq.png',full_page=True)
    assert el('.power').inner_text()=='EQ ON'
    assert second.locator('.power').text_content()=='EQ OFF'
    btn('.power')
    assert el('.fader input').nth(8).input_value()=='-2.5'
    btn('.power')
    el('.fader input').nth(8).press('ArrowUp')
    assert el('.fader input').nth(8).input_value()=='-2'
    btn('.eqbar .save')
    p.fill('dialog input','好みの音')
    p.click('dialog .primary')
    assert second.locator('.eqbar select option').last.text_content()=='好みの音'
    btn('.eqfooter input')
    btn('.next')
    assert el('.power').inner_text()=='EQ OFF'
    btn('.prev')
    assert el('.power').inner_text()=='EQ ON'
    assert el('.fader input').nth(8).input_value()=='-2'
    btn('.eq')
    el('.rail input').press('Home')
    assert el('.center').inner_text()=='L100'
    btn('.center')
    assert el('.rail input').input_value()=='0'
    el('.rail input').press('ArrowRight')
    btn('.mono')
    btn('.flip')
    btn('.loop')
    btn('.fwd')
    second.locator('.play').click()
    wait('instances[1].paused')
    p.click('#all')
    assert p.evaluate('instances[0].paused&&instances[1].paused')
    p.click('#all')
    assert p.evaluate('!instances[0].paused&&instances[1].paused')
    p.click('#sets')
    p.fill('dialog input','雨の夜')
    p.click('dialog .primary')
    p.wait_for_selector('dialog',state='hidden')
    p.click('nav button:first-child')
    btn('.next')
    p.click('#sets')
    p.click('dialog .choose')
    wait('instances[0].currentTime>=9.9')
    assert p.locator('article:visible').count()==2
    assert el('.center').inner_text()=='R20'
    assert el('.flip').get_attribute('aria-pressed')=='true'
    assert el('.mono').get_attribute('aria-pressed')=='true'
    assert el('.loop').get_attribute('title')=='単一ループ'
    assert p.evaluate('instances[0].paused&&instances[1].paused')
    p.click('#all')
    assert p.evaluate('!instances[0].paused&&instances[1].paused')
    p.click('nav button:last-child')
    wait('instances[2].readyState>0')
    p.click('#mini')
    wait('documentPictureInPicture.window?.document.querySelectorAll(".mini").length===3 || window.length>0')
    p.evaluate('documentPictureInPicture.window.document.querySelector(".mini .play").click()')
    assert p.evaluate('instances[0].paused')
    p.evaluate('documentPictureInPicture.window.close()')
    p.click('nav button:first-child')
    print('EQ memory, presets, independent playback, pan, mode switches, selective resume, sets and mini OK')
    def add(files):
        with p.expect_file_chooser() as chooser:
            btn('.plus')
        chooser.value.set_files(['/tmp/mimi-fixtures/'+f for f in files])
    add(['一章.flac','二章.mp3','短.wav'])
    wait('document.querySelector(".title small").textContent.includes("48 kHz")')
    assert el('.row').count()==3
    el('.row').last.drag_to(el('.row').nth(1))
    assert el('.row').nth(1).locator('.cut').inner_text()=='短.wav'
    btn('section .save')
    p.fill('input[name=folder]','テスト')
    p.click('dialog .primary')
    p.wait_for_selector('dialog',state='hidden')
    p.reload()
    btn('.folder')
    p.wait_for_selector('dialog .choose')
    assert 'テスト' in p.inner_text('dialog')
    p.click('dialog .choose')
    wait('document.querySelector(".title small").textContent.includes("48 kHz")')
    btn('.play')
    wait('instances[0].currentTime>.1')
    el('.row').nth(1).click()
    wait('document.querySelector(".title small").textContent.includes("Mono")')
    wait('document.querySelector(".title b").textContent.includes("mp3")')
    assert not errors,errors
    print('playlist persistence, WAV / MP3 / FLAC, reordering, auto-advance OK')
    p.click('nav button:last-child')
    btn('.eq')
    for width in (1440,1280,1150,1024,790,680,580,447,360,320):
        p.set_viewport_size({'width':width,'height':760})
        overflow=p.evaluate('''[...document.querySelectorAll("article:first-child *, header, body")].filter(e=>e.scrollWidth>e.clientWidth+3 && e.clientWidth && !e.matches(".head,.cut,svg,canvas,option,select")).map(e=>[e.className,e.scrollWidth,e.clientWidth])''')
        assert not overflow,(width,overflow)
    assert not errors,errors
    print('10 responsive sizes OK')
