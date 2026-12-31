"""Build-time conversion of the pinned Test 6 patch definitions. No shell is run."""
import re, pathlib, hashlib, sys
root=pathlib.Path(__file__).resolve().parents[1]
src=(root/'Wartales-Combined-Test.ps1').read_text()
dst=pathlib.Path(sys.argv[1])
dst.mkdir(exist_ok=True)
dll=pathlib.Path(sys.argv[2])
pak=src.split("Add-Type -TypeDefinition @'")[1].split("'@")[0]
# The old routines only validate temporary copies for migrations.
# Version 8 edits only data.cdb. The optional test also edits the old path manager.
assert pak.count('static void Apply(string file,bool menu)')==1
pak=pak.replace('static void Apply(string file,bool menu)', 'public static void LayersOnly(string file){Apply(file,false,true);}\n    static void Apply(string file,bool menu,bool layersOnly=false)')
anchor='string w=get(World), d=get("data.cdb");'
assert pak.count(anchor)==1
pak=pak.replace(anchor,'''if(layersOnly) {
                Replace(r,files["data.cdb"],PatchItems(get("data.cdb")),"data.cdb");
                return;
            }
            '''+anchor)
pak=pak.replace('static string MenuWorld(string w)', 'static string MenuWorld(string w,bool level=false)')
pak=pak.replace('            b.Append("if("+req+','''            if(level) {
                string check=path=="Knowledge"?"Mystery":path;
                b.Append("if(hasPath"+check+"(3)&&!"+local+"&&!"+key+"Started&&!"+key+"Accepted&&!"+key+endings[j]+"){"+
                    key+"Started=true;startMissionPlace(Dialog."+path+"Path1MissionDesc1,Place."+places[j]+");"+local+"=true;}\\n");
                continue;
            }
            b.Append("if("+req+''')
assert "if(level)" in pak
pak=pak.replace("bool layersOnly=false)", "bool layersOnly=false,bool level=false)")
pak=pak.replace("public static void LayersOnly", "public static void LevelThree(string file){Apply(file,false,true,true);}\n    public static void LayersOnly")
pak=pak.replace("if(layersOnly) {",'''if(layersOnly) {
                if(level){
                    string manager=get(World);
                    string fields=get("content/script/World.hx");
                    Require(manager,"WorldwidePathManager","CrimePath1MissionDesc1","hasPathMystery(3)","hasPathTrade(3)");
                    foreach(string path in new[]{"Crime","Knowledge","Trade","Might"})
                        Require(fields,"path"+path+"1Started","path"+path+"1Accepted");
                    Require(fields,"pathCrime1Ended","pathTrade1End","pathKnowledge1End","pathMight1Done");
                    Require(get(Tiltren+"EdoranBorderPost.prefab"),"pathKnowledge1Started");
                    Require(get("content/regions/Alazar_Aneding/Towns/T1/T1Tavern.l3d"),"pathTrade1Started");
                    Require(get("content/regions/Gosenberg_1/Towns/T3/T3Tavern.prefab"),"pathMight1Started");
                    Require(get(Tiltren+"GosenbergBorderPost.l3d"),"S1GosenbergBorderPostBandit1");
                    Replace(r,files[World],MenuWorld(manager,true),World);
                }''')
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
    lines.append(('if(always)' if i>=7 else '')+'{if(data['+a+']!='+x+')throw new Exception("Unexpected byte at '+a+'");data['+a+']='+y+';}')
blocks=re.findall(r"Replace-Block \$data (\w+) (\d+) .*?\('([^']+)'",src)
assert len(blocks)==26,len(blocks)
# Only the original DevMenu blocks are part of Test 8.
for addr,n,blob in blocks:
    if addr.startswith('0x'):
        lines.append('data=Replace(data,'+addr+','+n+',"'+blob+'");')
lines.append('Buffer.BlockCopy(BitConverter.GetBytes(data.Length),0,data,4,4);')
lines.append('''Setup.Check(Setup.Digest(data)==(always?existingHash:checkboxHash),"DevMenu checksum mismatch");return data;}
static byte[] Replace(byte[] d,int pos,int count,string encoded){
byte[] add=Convert.FromBase64String(encoded), result=new byte[d.Length-count+add.Length];
Buffer.BlockCopy(d,0,result,0,pos);Buffer.BlockCopy(add,0,result,pos,add.Length);
Buffer.BlockCopy(d,pos+count,result,pos+add.Length,d.Length-pos-count);return result;}
}''')
(dst/'GameData.cs').write_text('\n'.join(lines))
