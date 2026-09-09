import json
from html import escape
from pathlib import Path

root = Path(__file__).resolve().parent
data = json.loads((root / 'status.json').read_text())
rows = data['systems']
height = 290 + len(rows) * 40
svg = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 {height}" role="img" aria-labelledby="title desc">', '<title id="title">Zenonia 3 native restoration progress</title>', '<desc id="desc">Binary decompilation coverage is unmeasured. Each row records implementation and remaining acceptance work.</desc>', f'<rect width="960" height="{height}" rx="20" fill="#111820"/>', '<g font-family="-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif" fill="#edf2f7">']
def text(x, y, value, size=16, color='#edf2f7'):
    svg.append(f'<text x="{x}" y="{y}" font-size="{size}" fill="{color}">{escape(value)}</text>')
text(36, 46, 'ZENONIA 3 / NATIVE RESTORATION', 15, '#9fb1c4')
text(36, 98, 'Recovered foundations. Unfinished game.', 32)
text(36, 137, 'Binary decompiled: N/A — function inventory and matching are not established.', 17)
text(36, 175, data['corpus_label'], 20, '#74dbbd')
text(36, 210, 'Corpus parsing is not gameplay parity or percentage of original code recovered.', 14, '#9fb1c4')
text(36, 249, 'SYSTEM', 12, '#9fb1c4'); text(350, 249, 'CURRENT IMPLEMENTATION', 12, '#9fb1c4'); text(653,249,'REMAINING GATE',12,'#9fb1c4')
for i, row in enumerate(rows):
    y = 280 + i * 40
    if i % 2 == 0:
        svg.append(f'<rect x="24" y="{y-23}" width="912" height="36" rx="6" fill="#1b2530"/>')
    text(36,y,row['name']); text(350,y,row['implemented'],14,'#74dbbd'); text(653,y,row['remaining'],14,'#edc57d')
text(36,height-18,f"Audited {data['date']} · Source + tests + original-behavior evidence required for completion",12,'#9fb1c4')
svg.extend(['</g>','</svg>'])
(root / 'progress.svg').write_text('\n'.join(svg)+'\n')
