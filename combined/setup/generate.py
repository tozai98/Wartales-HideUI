"""Build-time conversion of the pinned Test 6 patch definitions. No shell is run."""
import re, pathlib, hashlib, sys
root=pathlib.Path(__file__).resolve().parents[1]
src=(root/'Wartales-Combined-Test.ps1').read_text()
dst=pathlib.Path(sys.argv[1])
dst.mkdir(exist_ok=True)
dll=pathlib.Path(sys.argv[2])
pak=src.split("Add-Type -TypeDefinition @'")[1].split("'@")[0]
# The old routines only validate temporary copies for migrations.
# The install path edits one entry, never the world or its script.
assert pak.count('static void Apply(string file,bool menu)')==1
pak=pak.replace('static void Apply(string file,bool menu)', 'public static void LayersOnly(string file){Apply(file,false,true);}\n    static void Apply(string file,bool menu,bool layersOnly=false)')
anchor='string w=get(World), d=get("data.cdb");'
assert pak.count(anchor)==1
pak=pak.replace(anchor,'''if(layersOnly) {
                Replace(r,files["data.cdb"],PatchItems(get("data.cdb")),"data.cdb");
                return;
            }
            '''+anchor)
(dst/'Archive.cs').write_text(pak)
lines=['using System;','static class GameData {','public const string Dll = "'+hashlib.sha256(dll.read_bytes()).hexdigest().upper()+'";']
hashes=re.findall(r"^\$(\w+Hash) = '([0-9A-F]{64})'",src,re.M)
assert len(hashes)==9
for key,value in hashes:
    lines.append('public const string '+key+'="'+value+'";')
lines.append('public static string[] Supported={'+','.join(k for k,v in hashes)+'};')
lines.append('public static byte[] Build(byte[] data,int mode){if(mode==3)return data; bool always=mode==2||mode==5;')
changes=re.findall(r'Change-Byte \$data (0x\w+) (0x\w+) (0x\w+)',src)
assert len(changes)==9
for i,(a,x,y) in enumerate(changes):
    lines.append(('if(always)' if i>=7 else '')+'{if(data['+a+']!='+x+')throw new Exception("Abweichung bei '+a+'");data['+a+']='+y+';}')
blocks=re.findall(r"Replace-Block \$data (\w+) (\d+) .*?\('([^']+)'",src)
assert len(blocks)==26,len(blocks)
# Only the original DevMenu blocks are part of Test 8.
for addr,n,blob in blocks:
    if addr.startswith('0x'):
        lines.append('data=Replace(data,'+addr+','+n+',"'+blob+'");')
lines.append('Buffer.BlockCopy(BitConverter.GetBytes(data.Length),0,data,4,4);')
lines.append('''Setup.Check(Setup.Digest(data)==(always?existingHash:checkboxHash),"DevMenu-Pruefsumme falsch");return data;}
static byte[] Replace(byte[] d,int pos,int count,string encoded){
byte[] add=Convert.FromBase64String(encoded), result=new byte[d.Length-count+add.Length];
Buffer.BlockCopy(d,0,result,0,pos);Buffer.BlockCopy(add,0,result,pos,add.Length);
Buffer.BlockCopy(d,pos+count,result,pos+add.Length,d.Length-pos-count);return result;}
}''')
(dst/'GameData.cs').write_text('\n'.join(lines))
