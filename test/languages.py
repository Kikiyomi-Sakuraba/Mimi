"""After npm run build, exercise all languages and the saved language in Chromium."""
from shutil import which
from playwright.sync_api import sync_playwright
import re
with sync_playwright() as pw:
    b = pw.chromium.launch(executable_path=which('chromium'))
    for locale, expected in [('ja-JP','ja'),('en-US','en'),('zh-CN','zh-CN'),('zh-TW','zh-TW'),('ko-KR','ko')]:
        p=b.new_page(locale=locale,viewport={'width':1360,'height':850})
        errors=[]
        p.on('pageerror',lambda e:errors.append(str(e)))
        p.set_default_timeout(5000)
        p.route("https://mimi.test/",lambda r:r.fulfill(path="dist/Mimi.html",content_type="text/html"))
        p.goto("https://mimi.test/")
        p.wait_for_selector('article .row')
        assert p.locator('html').get_attribute('lang')==expected
        def check(view):
            if expected!='ja':
                assert not re.search('[ぁ-んァ-ヶ]',p.locator('body').inner_text()), p.locator('body').inner_text()[:600]
            overflow=p.evaluate("""() => [...document.querySelectorAll('header,.mix,.queue section,.eqfooter,.prefTabs,.prefContent,dialog,.itemForm,.fadeFields,.colorRow,.prefRow,.actions,button')].filter(e=>e.clientWidth>0&&e.scrollWidth>e.clientWidth+3).map(e=>[e.className,e.scrollWidth-e.clientWidth])""")
            assert not overflow,(locale,view,overflow[:6])
        print(locale,p.locator('#settings').get_attribute('title'))
        p.locator('.eq').first.click()
        check('main')
        p.locator('.row .pencil').first.evaluate('e=>e.click()')
        p.wait_for_selector('dialog[open]')
        check('clip')
        p.keyboard.press('Escape')
        p.locator('nav button').first.click()
        p.set_viewport_size({'width':420,'height':620})
        check('compact')
        p.click('#help')
        for tab in range(4):
            p.click('#helpTab'+str(tab))
            check('help '+str(tab))
        p.keyboard.press('Escape')
        p.click('#alarm')
        for mode in ['time','delay']:
            p.click('[data-mode='+mode+']')
            check('alarm '+mode)
            p.locator('.alarmChoices button').first.dblclick()
            p.wait_for_selector('#alarmRange')
            check('edit '+mode)
            p.keyboard.press('Escape')
        p.keyboard.press('Escape')
        p.click('#settings')
        # Browser integration is desktop-only and is covered by test/setup.cjs.
        assert p.locator('[data-tab=audio]').count() == 0
        for tab in ['basic','look','wall','data']:
            p.click('[data-tab='+tab+']')
            check(tab)
        p.click('[data-tab=basic]')
        other='en' if expected=='ja' else 'ja'
        p.select_option('#language',other)
        p.wait_for_function("v=>JSON.parse(localStorage.getItem('mimi.prefs.v1'))?.language===v",arg=other)
        p.reload()
        p.wait_for_selector('article .row')
        assert p.locator('html').get_attribute('lang')==other
        assert not errors, errors
        p.close()
    b.close()
