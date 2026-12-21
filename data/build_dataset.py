#!/usr/bin/env python3
"""Build data/settlements.csv from authoritative sources.

Population: NSI National Register of Populated Places (NRNM) report
"units by selected criteria", Excel export converted losslessly to CSV for this repository,
population at 31.12.2025 and 31.12.2024
(data/raw/nrnm_settlements_YYYY.csv).
Coordinates/names/municipality: Bulgaria-geocoding settlements_loc.csv
(EKATTE-keyed, coordinates extracted from OpenStreetMap).
"""
import csv, re, pathlib, collections

ROOT = pathlib.Path(__file__).resolve().parent
RAW = ROOT / 'raw'

def nrnm(year):
    out = {}
    with open(RAW / f'nrnm_settlements_{year}.csv', encoding='utf-8') as f:
        for r in list(csv.reader(f))[4:]:
            if not r[1]: continue
            out[str(r[1]).zfill(5)] = (r[2], r[3], int(float(r[4])))
    return out

n25, n24 = nrnm('2025'), nrnm('2024')
loc = {}
with open(RAW / 'settlements_loc.csv', encoding='utf-8') as f:
    for row in csv.DictReader(f):
        loc[row['ekatte'].zfill(5)] = row

pat = re.compile(r'^(гр\.|с\.|ман\.)\s*(.+?),\s*общ\.\s*(.+?),\s*обл\.\s*(.+)$')
rows = []
for ekatte, (bg, en, pop) in sorted(n25.items()):
    m = pat.match(bg)
    assert m, bg
    prefix, name, muni, district = m.groups()
    kind = 'town' if prefix == 'гр.' else 'village'
    name_en = re.sub(r'\s+(village|town|monastery)$', '', en.split(',')[0].strip())
    name_en = re.sub(r'^town of ', '', name_en)
    lon = lat = None
    if ekatte in loc and ',' in loc[ekatte]['geo']:
        lon, lat = (float(v) for v in loc[ekatte]['geo'].split(','))
    rows.append(dict(ekatte=ekatte, name_bg=name, name_en=name_en, municipality=muni,
                     district=district, kind=kind, lon=lon, lat=lat,
                     pop2025=pop, pop2024=n24.get(ekatte, (None, None, pop))[2]))

# Settlements missing from the geocoding file (new/renamed): place at
# their municipality centroid with a small deterministic offset.
centroid = {}
for r in rows:
    if r['lon'] is not None:
        centroid.setdefault((r['municipality'], r['district']), []).append((r['lon'], r['lat']))
for r in rows:
    if r['lon'] is None:
        pts = centroid[(r['municipality'], r['district'])]
        r['lon'] = sum(p[0] for p in pts) / len(pts) + (int(r['ekatte']) % 17 - 8) * 0.004
        r['lat'] = sum(p[1] for p in pts) / len(pts) + (int(r['ekatte']) % 13 - 6) * 0.004
        print('centroid-placed', r['ekatte'], r['name_bg'], r['municipality'])

assert len(rows) == 5256
assert sum(r['pop2025'] for r in rows) == 6423207
assert sum(r['pop2024'] for r in rows) == 6437360
assert sum(1 for r in rows if r['pop2025'] == 0) == 192
assert sum(1 for r in rows if r['kind'] == 'town') == 257
for r in rows:
    assert 22.2 < r['lon'] < 28.8 and 41.1 < r['lat'] < 44.4, r

with open(ROOT / 'settlements.csv', 'w', newline='', encoding='utf-8') as f:
    w = csv.writer(f, delimiter=';')
    w.writerow(['ekatte','name_bg','name_en','municipality','district','kind','lon','lat','pop2025','pop2024'])
    for r in rows:
        w.writerow([r['ekatte'], r['name_bg'], r['name_en'], r['municipality'], r['district'],
                    r['kind'], f"{r['lon']:.5f}", f"{r['lat']:.5f}", r['pop2025'], r['pop2024']])
print('wrote', len(rows), 'settlements')
