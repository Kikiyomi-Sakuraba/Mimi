// Use the MP4 / Matroska demuxers for related file extensions, regardless of OS MIME associations.
const audio = {
  wav: 'audio/wav',
  mp3: 'audio/mpeg',
  flac: 'audio/flac',
  ogg: 'audio/ogg',
  oga: 'audio/ogg',
  opus: 'audio/ogg',
  aac: 'audio/aac',
  m4a: 'audio/mp4',
}
const video = {
  mp4: 'video/mp4',
  m4v: 'video/mp4',
  mov: 'video/mp4',
  mkv: 'video/webm',
  webm: 'video/webm',
}
const types = { ...audio, ...video }
const extensions = Object.keys(types)
const mime = (name) => {
  const ext = /\.([a-z0-9]+)$/i.exec(name)?.[1].toLowerCase()
  return Object.hasOwn(types, ext) ? types[ext] : undefined
}
const videoFile = (name) => mime(name)?.startsWith('video/') === true
module.exports = { mime, extensions, videoFile }
