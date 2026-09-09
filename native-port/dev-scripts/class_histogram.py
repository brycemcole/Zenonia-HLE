import re
from collections import Counter

classes = Counter()
with open("native-port/diagnostics/re/z3-armv7.nm") as handle:
    for line in handle:
        match = re.search(r"__ZN(d+)([A-Za-z_][A-Za-z0-9_]*)", line)
        if match:
            classes[match.group(2)] += 1

for name, count in classes.most_common(40):
    if count >= 3:
        print(name, count)
