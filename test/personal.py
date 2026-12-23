"""Test the packaged HTML with an image rendered from the included demo artwork."""
from pathlib import Path
from playwright.sync_api import sync_playwright
from shutil import which

with sync_playwright() as pw:
    browser=pw.chromium.launch(executable_path=which('chromium'))
    p=browser.new_page(color_scheme='dark',viewport={'width':1370,'height':900})
    p.set_default_timeout(6000)
    errors=[]
    p.on('pageerror',lambda err:errors.append(str(err)))
    p.route('https://mimi.test/',lambda r:r.fulfill(path='dist/Mimi.html',content_type='text/html'))
    p.goto('https://mimi.test/')
    p.wait_for_selector('article .art svg')
    demo=browser.new_page(viewport={'width':1440,'height':920})
    demo.set_content('<style>body{margin:0}svg{width:100%;height:100%}</style>'+p.locator('article .art svg').first.evaluate('e=>e.outerHTML').replace('viewBox="0 0 80 80"', 'viewBox="0 12 80 51"'))
    demo.screenshot(path='/tmp/mimi-sample31.png')
    demo.close()
    click=p.click
    def slider(key,v):
        p.locator('#'+key).evaluate('(e,v)=>{e.value=v;e.dispatchEvent(new Event("input"));e.dispatchEvent(new Event("change"))}',v)
    def color(i):
        return p.locator('article').nth(i).evaluate('e=>getComputedStyle(e).getPropertyValue("--a").trim()')
    click('nav button:last-child')
    click('#settings')
    click('[data-tab=look]')
    assert [color(i) for i in range(3)]==['#b9a2ff','#70ddc4','#ffb482']
    p.fill('.colorRow:first-child input[type=text]','#82caff')
    p.keyboard.press('Enter')
    assert color(0)=='#82caff'
    assert color(1)!='#70ddc4'
    p.fill('[data-i="2"] input[type=text]','#ff92b4')
    p.keyboard.press('Enter')
    assert color(1)=='#ff92b4'
    click('[data-theme=light]')
    assert color(0) not in ['#6643bc','#82caff']
    click('[data-theme=dark]')
    click('.resetColors')
    assert color(1)=='#70ddc4'
    click('[data-tab=wall]')
    with p.expect_file_chooser() as fc:
        click('#pickImage')
    fc.value.set_files('/tmp/mimi-sample31.png')
    p.wait_for_selector('body.wall')
    assert p.input_value('#opacity')=='50'
    slider('opacity',67)
    slider('glass',66)
    slider('blur',5)
    assert p.inner_text('#opacity+output')=='67%'
    assert p.evaluate('getComputedStyle(document.querySelector("article")).backdropFilter')=='blur(5px)'
    click('[data-tab=look]')
    click('[data-theme=light]')
    assert p.evaluate('getComputedStyle(document.querySelector("article")).backgroundColor') != 'rgb(255, 255, 255)'
    click('[data-theme=dark]')
    click('[data-tab=wall]')
    p.check('#miniGlass')
    click('dialog .x')
    p.mouse.move(0,0)
    p.wait_for_timeout(350)
    p.screenshot(path='/tmp/Mimi31-wall.png')
    p.evaluate('window.mimiSaveForExit()')
    p.reload()
    p.wait_for_selector('body.wall.wallMini')
    click('#settings')
    click('[data-tab=wall]')
    assert p.input_value('#opacity')=='67'
    for width in (440,400,380):
        p.set_viewport_size({'width':width,'height':600})
        for tab in ('basic','look','wall','audio','data'):
            click('[data-tab='+tab+']')
            problems=p.evaluate('''[...document.querySelectorAll("dialog .prefTabs,dialog [data-page],dialog .colorRow,dialog .lookRange,dialog .prefContent")].filter(x=>x.clientWidth>0 && x.scrollWidth>x.clientWidth+1).map(x=>[x.className,x.scrollWidth,x.clientWidth])''')
            assert not problems,(tab,width,problems)
    click('[data-tab=wall]')
    click('#clearImage')
    p.wait_for_selector('body.wall',state='detached')
    assert not errors,errors
    print('Palette, theme contrast, backdrop, sliders, image persistence/removal and narrow settings OK')
    browser.close()
