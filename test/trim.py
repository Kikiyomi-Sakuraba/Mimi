from playwright.sync_api import sync_playwright
from pathlib import Path
from shutil import which

with sync_playwright() as pw:
    b = pw.chromium.launch(executable_path=which('chromium'))
    p=b.new_page(viewport={'width':1250,'height':900})
    p.add_init_script('window.players=[]; window.Audio=class extends Audio { constructor(...args){super(...args);players.push(this)} }')
    p.route('https://mimi.test/',lambda r:r.fulfill(path='dist/Mimi.html',content_type='text/html'))
    p.route('https://mimi.test/fade.js',lambda r:r.fulfill(path='src/fade.js',content_type='text/javascript'))
    p.goto('https://mimi.test/')
    p.wait_for_function('players[0]?.duration>0')
    p.evaluate('players[0].currentTime=8')
    p.locator('.row .pencil').first.click()
    p.click('.here')
    assert p.input_value('#begin')=='0:08'
    p.fill('#begin','0:01')
    p.click('.until')
    assert p.input_value('#endAt')=='0:08'
    p.click('.resetClip')
    rail=p.locator('.dual').bounding_box()
    for key,fraction,want in [('left',.25,'0:09'),('right',.75,'0:27')]:
        thumb=p.locator('.handle.'+key)
        thumb.hover()
        p.mouse.down()
        p.mouse.move(rail['x']+rail['width']*fraction,rail['y']+16,steps=9)
        p.mouse.up()
        assert p.input_value('#begin' if key=='left' else '#endAt')==want
    p.press('.left','ArrowRight')
    assert p.input_value('#begin')=='0:10'
    p.fill('#alias','雨音の好きなところ')
    p.fill('#begin','0:09')
    p.click('#fadeIn');p.click('#fadeOut')
    p.fill('#fadeSec','1.5')
    p.mouse.move(30,30)
    p.locator('dialog').screenshot(path='/tmp/m41range.png')
    p.fill('#begin','31')
    p.click('.itemForm .primary')
    assert p.locator('.itemForm [role=alert]').inner_text()
    p.fill('#begin','9')
    p.click('.itemForm .primary')
    p.wait_for_function('players[0].currentTime===9')
    p.locator('.row .pencil').first.click()
    assert p.input_value('#fadeSec')=='1.5'
    assert p.locator('#fadeOut').get_attribute('aria-pressed')=='true'
    for width in [320,360,440,480,700]:
        p.set_viewport_size({'width':width,'height':580})
        assert p.evaluate('document.querySelector("dialog").scrollWidth<=document.querySelector("dialog").clientWidth+1'),width
    samples=p.evaluate("""async()=>{
      const {schedule}=await import('/fade.js')
      const ctx=new OfflineAudioContext(1,48000*4,48000)
      const src=ctx.createConstantSource(),gain=ctx.createGain()
      src.connect(gain).connect(ctx.destination)
      src.start()
      schedule(ctx,gain.gain,{currentTime:7,duration:12,readyState:4,playbackRate:1},{start:7,end:11,fadeIn:1,fadeOut:1})
      const buf=(await ctx.startRendering()).getChannelData(0)
      return [0,.5,1,2,3,3.5,3.999].map(t=>buf[Math.round(t*48000)])
    }""")
    print('Range editor and fades',samples)
    for x,y in zip(samples,[0,.5,1,1,1,.5,.001]):assert abs(x-y)<.001
    b.close()
