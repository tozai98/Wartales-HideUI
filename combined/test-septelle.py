"""Small synthetic PAK for the Windows installer test. No game files required."""
import hashlib, pathlib, re, struct, sys, zlib
p = pathlib.Path('combined/Wartales-Combined-Test.ps1').read_text()
start = re.search('public const string Start = "(.*?)";', p)[1]
old = re.search('original!="(.*?)"', p)[1].replace('/*if(', '/*if (').replace('3)&&!', '3) && !').replace('){world.', '){\n\tworld.')
old = old.replace('=true;', ' = true;\n\t').replace('1,Place.', '1, Place.').replace(';notify(', ';\n\tnotify(')
old = old.replace('*/',' ' * 34+'*/')
assert len(start)<=len(old)
layers = re.findall('"(Layer(?:Rare|Unco)\\w+)"',p)
assert len(layers)==10
world='content/regions/Worldwide/POI/RegionWorldwide.prefab'
root='content/regions/Alazar_Aneding/POI/'
files={
 world:'WorldwidePathManager CrimePath1MissionDesc1 CrimePath1MissionDesc2 CrimePath1MissionDesc3 CrimePath1MissionDesc4 CrimePath1NotifLieutenant S1CrimePath1LieutenantLeader world.pathCrime1GuardCounter '+old,
 'content/script/World.hx':'pathCrime1Started pathCrime1Accepted pathCrime1Ended pathCrime1GuardCounter',
 root+'GosenbergBorderPost.l3d':'S1GosenbergBorderPostBandit1 S1GosenbergBorderPostBandit2 PathCrimeM1 removeAccompany goalDone S1PrisonCriminalDaughter1',
 root+'Prison.l3d':'S1PrisonCriminalDaughter1 onRecruit onAccompanyFightEvent pathCrime1GuardCounter S1CriminalPath1Leader',
 root+'Region.prefab':'S1PeraultLieutenantGroup S1CrimePath1LieutenantLeader S1CriminalPath1Leader world.pathCrime1Ended onEndFight BorderGosenberg',
 'content/systemic/npcs.prefab':'PatrolGuardLeader MilitiaGuardLeader',
 'data.cdb':'CrimePath1NotifLieutenant PathCrimeM1 RecipeOilProcPoison1 OilProcPoison1 '+''.join('{"id": "%s", "hideInCheatMenu": true,"type": "ArmorLayer"}'%i for i in layers)+'{"id":"BundleArmorT1","hideInCheatMenu": true,"type":"BundleForge"}'
}
def pack():
    tree={}
    for path, data in files.items():
        parent=tree
        *dirs,name=path.split('/')
        for d in dirs:parent=parent.setdefault(d,{})
        parent[name]=data.encode()
    blob=bytearray()
    def entry(name, value):
        key=bytes([len(name)])+name.encode()
        if isinstance(value,dict):
            return key+b'\1'+struct.pack('<I',len(value))+b''.join(entry(k,v) for k,v in value.items())
        pos=len(blob)
        blob.extend(value)
        return key+b'\0'+struct.pack('<III',pos,len(value),zlib.adler32(value))
    index=entry('',tree)+b'DATA'
    return b'PAK\0'+struct.pack('<II',len(index)+12,len(blob))+index+blob
pathlib.Path('sample.pak').write_bytes(pack())
files[world]=files[world].replace(old,start.ljust(len(old)))
files['data.cdb']=files['data.cdb'].replace(': true',':false',10)
pathlib.Path('expected.pak').write_bytes(pack())
files[world]=files[world].replace(start.ljust(len(old)),old)+' /*hasPathMystery(3) hasPathTrade(3)*/ TradePath1MissionDesc1 MightPath1MissionDesc1 KnowledgePath1MissionDesc1 world.pathTrade1TiltrenDone world.dragonBonesStart world.pathMight1Accepted '+(' '*950)+'} function onDelayed(){} //function onInit(){'+(' '*1200)+'//}'
files['content/script/World.hx']='world = {'+' : '*100+files['content/script/World.hx']
files[root+'EdoranBorderPost.prefab']='pathKnowledge1Started'
files['content/regions/Alazar_Aneding/Towns/T1/T1Tavern.l3d']='pathTrade1Started'
files['content/regions/Gosenberg_1/Towns/T3/T3Tavern.prefab']='pathMight1Started'
files['data.cdb']=files['data.cdb'].replace(':false',': true')
for path,ending in zip(['Crime','Trade','Knowledge','Might'],['Ended','End','End','Done']):
    for suffix in ['Started','Accepted',ending]:
        files['content/script/World.hx']+=' path'+path+'1'+suffix
pathlib.Path('menu.pak').write_bytes(pack())

# Exercise the check-only path with inert synthetic inputs in an isolated folder.
# Only this temporary test copy receives fixture-specific expected digests.
import base64
sandbox = pathlib.Path('preview-fixture')
sandbox.mkdir()
(sandbox/'res.pak').write_bytes(pack())
buf = bytearray(21*1024*1024)
changes = re.findall(r'Change-Byte \$data (0x\w+) (0x\w+) (0x\w+)', p)
for addr,old,new in changes:
    buf[int(addr,16)] = int(old,16)
(sandbox/'hlboot.dat').write_bytes(buf)
def fixture_digest(source, key):
    return re.sub(r"\$"+key+r" = '[0-9A-F]{64}'", "$"+key+" = '"+hashlib.sha256(buf).hexdigest().upper()+"'", source)
fixture = fixture_digest(p,'originalHash')
for addr,old,new in changes:
    buf[int(addr,16)] = int(new,16)
for legacy,key in [(True,'existingHash'),(False,'questExistingHash')]:
    for addr,n,data in re.findall(r"Replace-Block \$data (\w+) (\d+) .*?\('([^']+)'",p):
        if addr.startswith('0x') != legacy:
            continue
        a=int(addr,0)
        assert a+int(n)<=len(buf)
        buf[a:a+int(n)] = base64.b64decode(data)
    struct.pack_into('<I',buf,4,len(buf))
    fixture=fixture_digest(fixture,key)
(sandbox/'preview.ps1').write_text(fixture, encoding='utf-8')

# Compare every byte, including both world scripts, with an independent fixture.
files['data.cdb']=files['data.cdb'].replace(': true',':false',10)
pathlib.Path('layers-only.pak').write_bytes(pack())
