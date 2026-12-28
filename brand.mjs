import fs from 'node:fs'
import * as R from 'resedit'
import assert from 'node:assert/strict'
const version = JSON.parse(fs.readFileSync('package.json')).version.split('.').map(Number)
const exe = R.NtExecutable.from(fs.readFileSync(process.argv[2]), { ignoreCert: true })
const res = R.NtExecutableResource.from(exe)
const icons = R.Data.IconFile.from(fs.readFileSync('desktop/mimi.ico')).icons.map((i) => i.data)
const groups = R.Resource.IconGroupEntry.fromEntries(res.entries)
assert(groups.length && icons.length === 8)
for (const g of groups)
  R.Resource.IconGroupEntry.replaceIconsForResource(res.entries, g.id, g.lang, icons)
for (const v of R.Resource.VersionInfo.fromEntries(res.entries)) {
  for (const loc of v.getAllLanguagesForStringValues()) {
    v.setFileVersion(...version, 0, loc.lang)
    v.setProductVersion(...version, 0, loc.lang)
    v.setStringValues(loc, {
      FileDescription: 'Mimi',
      ProductName: 'Mimi',
      InternalName: 'Mimi',
      OriginalFilename: 'Mimi.exe',
      CompanyName: 'Mimi',
      LegalCopyright: '© 2026 Kikiyomi-Sakuraba',
    })
  }
  v.outputToResourceEntries(res.entries)
}
res.outputResource(exe)
fs.writeFileSync(process.argv[3], Buffer.from(exe.generate()))
const check = R.NtExecutableResource.from(R.NtExecutable.from(fs.readFileSync(process.argv[3])))
for (const g of R.Resource.IconGroupEntry.fromEntries(check.entries)) {
  const actual = g.getIconItemsFromEntries(check.entries)
  assert.equal(actual.length, icons.length)
  actual.forEach((x, i) =>
    assert(Buffer.from(x.bin ?? x.generate()).equals(Buffer.from(icons[i].bin ?? icons[i].generate()))),
  )
}
console.log('Mimi resources verified', check.entries.length)
const builds = R.Resource.VersionInfo.fromEntries(check.entries)
assert(builds.length > 0)
for (const v of builds)
  for (const lang of v.getAllLanguagesForStringValues()) {
    const values = v.getStringValues(lang)
    assert.equal(values.ProductName, 'Mimi')
    assert.equal(values.OriginalFilename, 'Mimi.exe')
    assert.equal(values.FileVersion, [...version, 0].join('.'))
    assert.equal(values.ProductVersion, values.FileVersion)
  }
