// Only page metadata, the active video and images linked to this exact watch page.
export function candidates(video, doc = document) {
  const urls = new Set()
  function add(raw) {
    if (!raw || raw.length > 2048 || urls.size >= 6) return
    try {
      const url = new URL(raw, doc.baseURI)
      url.hash = ''
      if (url.href.length <= 2048) urls.add(url.href)
    } catch {}
  }
  for (const selector of [
    'meta[property="og:image"]',
    'meta[property="og:image:secure_url"]',
    'meta[name="twitter:image"],meta[property="twitter:image"],meta[name="twitter:image:src"]',
    'meta[itemprop="thumbnailUrl"],link[itemprop="thumbnailUrl"],link[rel="image_src"]',
  ]) {
    const el = doc.querySelector(selector)
    add(el?.content || el?.href)
  }
  add(video.poster)
  if (doc.location.hostname === 'www.nicovideo.jp') {
    const id = doc.location.pathname.split('/')[2]
    if (/^(?:sm|so|nm)?\d+$/.test(id)) {
      const img = doc.querySelector(
        'a[href="/watch/' +
          id +
          '"] img, a[href="https://www.nicovideo.jp/watch/' +
          id +
          '"] img, img[itemprop="thumbnailUrl"]',
      )
      if (img?.complete && img.naturalWidth && img.clientWidth) add(img.currentSrc || img.src)
      for (const el of Array.from(doc.querySelectorAll('script[type="application/ld+json"]')).slice(
        0,
        4,
      )) {
        try {
          const text = el.textContent
          if (text.length > 262144) continue
          const data = JSON.parse(text)
          const obj = Array.isArray(data) ? data[0] : data
          if (obj?.['@type'] === 'VideoObject') {
            const value = obj.thumbnailUrl
            add(Array.isArray(value) ? value[0] : value)
          }
        } catch {}
      }
    }
  }
  return [...urls]
}
