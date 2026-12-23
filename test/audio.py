"""Render real samples through the same channel code as Mimi."""
from pathlib import Path
from playwright.sync_api import sync_playwright
from math import isclose

with sync_playwright() as pw:
    b=pw.chromium.launch(executable_path='/usr/bin/chromium')
    p=b.new_page()
    p.route('https://mimi.test/**',lambda r:r.fulfill(body=Path('src/'+r.request.url.split('/')[-1]).read_text(),content_type='text/javascript') if r.request.url.endswith('.js') else r.fulfill(body='<!doctype html>',content_type='text/html'))
    p.goto('https://mimi.test/')
    values=p.evaluate("""async()=>{
      const {channel}=await import('/audio.js')
      const result={}
      for (const mode of ['plain','flip','mono','left','right','bypass','cut','boost','vol','two']){
        const rate=48000
        const ctx=new OfflineAudioContext(2,rate,rate)
        for(let j=0;j<(mode==='two'?2:1);j++){
          const src=ctx.createBufferSource()
          const buf=ctx.createBuffer(2,rate,rate)
          const l=buf.getChannelData(0),r=buf.getChannelData(1)
          for(let i=0;i<rate;i++) l[i]=Math.sin(2*Math.PI*i*1000/rate)*.2
          src.buffer=buf
          const ch=channel(ctx,src,ctx.destination)
          ch.controls({vol:mode==='vol'?50:100,flip:mode==='flip'||j===1,mono:mode==='mono',balance:mode==='right'?100:mode==='left'?-100:0})
          const gains=Array(10).fill(0)
          gains[5]=mode==='boost'?6:-6
          ch.eq({on:['cut','boost'].includes(mode)||j===1,gains})
          src.start()
        }
        const rendered=await ctx.startRendering()
        result[mode]=[0,1].map(k=>Math.max(...rendered.getChannelData(k).slice(rate/2)))
      }
      return result
    }""")
    for mode,(x,y) in {'plain':(.2,0),'flip':(0,.2),'mono':(.1,.1),'left':(.2,0),'right':(0,.2),'bypass':(.2,0),'cut':(.2*10**(-.3),0),'boost':(.2*10**.3,0),'vol':(.1,0),'two':(.2,.2*10**(-.3))}.items():
        a,b=values[mode]
        print(mode,round(a,5),round(b,5))
        assert abs(x-a)<.0002 and abs(y-b)<.0002
