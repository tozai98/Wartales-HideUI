from pathlib import Path
import re
s=Path('generated/GameData.cs').read_text()
fixture=Path('preview-fixture/preview.ps1').read_text()
for name in ['originalHash','existingHash','questExistingHash']:
    value=re.search(r"\$"+name+r" = '([0-9A-F]{64})'",fixture)[1]
    s=re.sub('string '+name+'="[0-9A-F]{64}"','string '+name+'="'+value+'"',s)
Path('generated/Fixture.cs').write_text(s)
