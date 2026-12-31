param([switch]$CheckOnly)
# Combined Test 6. CheckOnly prepares option 2 on temporary copies only.
# No registry, network, execution policy or save-game changes.
$questCheckboxHash = '22F3FBEBC852165C7089BE56F878C0F0EF1EECD307CED979573512C3CE2A8264'
$questExistingHash = '50796E2DB9478F07E490267E731AD47245EB3BC3B1C32E2F2DC8EB9C782FB113'
$ErrorActionPreference = 'Stop'
$originalHash = '390D66628B94624EE72FA6D18AD8F47930ABD9FC2538D188EA4EE1CB24512E0E'
$checkboxHash = '2132E8DD1DC6B46FB11962875078AFB9B4DCFAD2B3D4069F6DF1DCCD841E8B8B'
$existingHash = '20552691B6C9FAA59E1E4801A78272A1DD14D7998D00EB6C6ED0FC71A2A58326'
$combinedCheckboxHash = '9AAAFB951C1FA6300056BE1658123B1B069CAA785A02815F9E5B00F48F4FA95B'
$combinedExistingHash = '5D64F83E40637F6CBA8AB8FBADA4475F2939B144E9D03783ADBC665A6FD8AB0D'
$test1CheckboxHash = 'A593A475BEB43C64EB32C7214A5A4EF1F062EA82526642930B72BD9AA23A4FEF'
$test1ExistingHash = 'FF1ABBEB102C7F793D00DDE3E68AD73945C5F1878D71A739A70E6D837DA2E87B'
$base = Join-Path $PSScriptRoot 'hlboot.dat'
$backup = Join-Path $PSScriptRoot 'hlboot.dat.devmenu.390d66628b94.bak'
function Hash-Bytes([byte[]]$data) {
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($data)).Replace('-', '') } finally { $sha.Dispose() }
}
function Change-Byte([byte[]]$data, [int]$offset, [byte]$expected, [byte]$replacement) {
    if ($data[$offset] -ne $expected) { throw ('Unexpected byte at 0x{0:X}' -f $offset) }
    $data[$offset] = $replacement
}
function Replace-Block([byte[]]$data, [int]$start, [int]$oldLength, [byte[]]$replacement) {
    if ($start -lt 0 -or $oldLength -lt 0 -or ($start + $oldLength) -gt $data.Length) { throw 'Invalid patch range.' }
    [byte[]]$result = New-Object byte[] ($data.Length - $oldLength + $replacement.Length)
    [Array]::Copy($data, 0, $result, 0, $start)
    [Array]::Copy($replacement, 0, $result, $start, $replacement.Length)
    [Array]::Copy($data, ($start + $oldLength), $result, ($start + $replacement.Length), ($data.Length - $start - $oldLength))
    return ,$result
}
if (-not ('SeptellePak' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Text;
using System.Collections.Generic;
using System.Text.RegularExpressions;

public static class SeptellePak {
    static readonly Encoding Latin = Encoding.GetEncoding(28591);
    const string World = "content/regions/Worldwide/POI/RegionWorldwide.prefab";
    const string Tiltren = "content/regions/Alazar_Aneding/POI/";
    static readonly string[] Layers = {
        "LayerUncoArmor","LayerUncoGuard","LayerUncoDexterity","LayerUncoStrength","LayerUncoCritical",
        "LayerRareArmor","LayerRareGuard","LayerRareDexterity","LayerRareStrength","LayerRareCritical"
    };
    public const string Start = "if(!vars.crimePath1Started&&!world.pathCrime1Started&&!world.pathCrime1Accepted&&!world.pathCrime1Ended){world.pathCrime1Started=true;startMissionPlace(Dialog.CrimePath1MissionDesc1,Place.BorderGosenberg);vars.crimePath1Started=true;}";
    public static string PatchWorld(string s) {
        string anchor = "/*if (hasPathCrime(3) && !vars.crimePath1Started)";
        int i = s.IndexOf(anchor,StringComparison.Ordinal);
        if(i<0 || i!=s.LastIndexOf(anchor,StringComparison.Ordinal)) throw new Exception("Old Crime Path start block missing or ambiguous.");
        int end = s.IndexOf("*/",i,StringComparison.Ordinal);
        if(end<0 || end-i>340) throw new Exception("Unexpected Crime Path block.");
        int len = end+2-i;
        string original = Regex.Replace(s.Substring(i,len),@"\s+","");
        if(original!="/*if(hasPathCrime(3)&&!vars.crimePath1Started){world.pathCrime1Started=true;notify(//Dialog.CrimePath1Started);startMissionPlace(Dialog.CrimePath1MissionDesc1,Place.BorderGosenberg);vars.crimePath1Started=true;}*/" || Start.Length>len)
            throw new Exception("Unsupported Crime Path start script.");
        return s.Remove(i,len).Insert(i,Start.PadRight(len));
    }
    public static string PatchItems(string s) {
        foreach(string id in Layers) {
            var idRegex = new Regex("\"id\"\\s*:\\s*\""+id+"\"");
            var hits = idRegex.Matches(s);
            if(hits.Count!=1) throw new Exception("Missing or duplicate layer "+id);
            int i = hits[0].Index;
            int next = Regex.Match(s.Substring(i+hits[0].Length),"\"id\"\\s*:").Index;
            string row = s.Substring(i,Math.Min(4096,next+hits[0].Length));
            var flag = Regex.Matches(row,"\"hideInCheatMenu\"\\s*:\\s+true\\b");
            if(flag.Count!=1 || !Regex.IsMatch(row,"\"type\"\\s*:\\s*\"ArmorLayer\""))
                throw new Exception("Unexpected layer data for "+id);
            int pos=i+flag[0].Index+flag[0].Length-5;
            s=s.Remove(pos,5).Insert(pos,"false");
        }
        return s;
    }
    class Entry { public long Offset, Check; public int Size; public uint Adler; }
    static void ReadNode(BinaryReader r,string parent,Dictionary<string,Entry> files,int depth,long limit) {
        if(depth>32 || r.BaseStream.Position>=limit) throw new Exception("Invalid archive tree.");
        string name=Encoding.UTF8.GetString(r.ReadBytes(r.ReadByte()));
        string path=parent.Length==0?name:parent+"/"+name;
        int kind=r.ReadByte();
        if(kind==1) {
            int count=r.ReadInt32();
            if(count<0 || count>100000) throw new Exception("Bad directory size.");
            for(int i=0;i<count;i++) ReadNode(r,path,files,depth+1,limit);
        } else if(kind==0) {
            var e=new Entry(); e.Offset=limit+r.ReadUInt32(); e.Size=r.ReadInt32();
            e.Check=r.BaseStream.Position; e.Adler=r.ReadUInt32();
            if(e.Size<0 || e.Offset+e.Size>r.BaseStream.Length) throw new Exception("Invalid PAK entry.");
            files.Add(path,e);
        } else throw new Exception("Unsupported PAK entry format.");
    }
    static uint Adler(byte[] b) {
        uint a=1,c=0;
        for(int i=0;i<b.Length;i++){a=(a+b[i])%65521;c=(c+a)%65521;}
        return (c<<16)|a;
    }
    static string Read(BinaryReader r,Entry e,string path) {
        if(e.Size>64000000) throw new Exception("Unexpected file size for "+path);
        r.BaseStream.Position=e.Offset;
        byte[] b=r.ReadBytes(e.Size);
        if(b.Length!=e.Size || Adler(b)!=e.Adler) throw new Exception("Checksum mismatch for "+path);
        return Latin.GetString(b);
    }
    static void Replace(BinaryReader r,Entry e,string data,string path) {
        byte[] b=Latin.GetBytes(data);
        if(b.Length!=e.Size) throw new Exception("Size mismatch for "+path);
        e.Adler=Adler(b);
        Stream f=r.BaseStream; f.Position=e.Offset; f.Write(b,0,b.Length);
        f.Position=e.Check; f.Write(BitConverter.GetBytes(e.Adler),0,4); f.Flush();
        if(Read(r,e,path)!=data) throw new Exception("Write verification failed for "+path);
    }
    static void Require(string s,params string[] tokens) {
        foreach(string t in tokens) if(!s.Contains(t)) throw new Exception("Missing Septelle dependency: "+t);
    }
    // Called only on a temporary copy. All offsets are read from this archive.
    public static void Patch(string file) { Apply(file,false); }
    public static void Patch4(string file) { Apply(file,true); }
    static string AddRequests(string s) {
        const string prefix="world = {";
        const string fields="pmMenu4:true,pmCrime:false,pmKnowledge:false,pmTrade:false,pmMight:false,";
        if(!s.StartsWith(prefix) || s.Contains("pmMenu4")) throw new Exception("Unexpected World.hx");
        int end=s.IndexOf("pathCrime1Started",StringComparison.Ordinal);
        string part=s.Substring(prefix.Length,end-prefix.Length);
        string packed=fields+part.Replace(" : ",":");
        if(packed.Length>part.Length) throw new Exception("World.hx size changed.");
        return prefix+packed.PadRight(part.Length)+s.Substring(end);
    }
    static string MenuWorld(string w) {
        const string anchor="/*if (hasPathCrime(3) && !vars.crimePath1Started)";
        int i=w.IndexOf(anchor,StringComparison.Ordinal);
        int tail=w.IndexOf("//function onInit(){",i,StringComparison.Ordinal);
        int end=w.IndexOf("//}",tail,StringComparison.Ordinal);
        if(tail-i<1000 || end-tail<700 || end-i>4300) throw new Exception("Unexpected manager layout.");
        string body=w.Substring(i,tail-i);
        Require(body,"function onDelayed","world.pathTrade1TiltrenDone","world.dragonBonesStart","world.pathMight1Accepted");
        Require(w,"TradePath1MissionDesc1","MightPath1MissionDesc1","KnowledgePath1MissionDesc1");
        string[] paths={"Crime","Knowledge","Trade","Might"};
        string[] places={"BorderGosenberg","BorderEdoran","T1","T3"};
        string[] endings={"Ended","End","End","Done"};
        var b=new StringBuilder();
        for(int j=0;j<4;j++) {
            string path=paths[j], key="world.path"+path+"1", req="world.pm"+path;
            string local="vars."+Char.ToLowerInvariant(path[0])+path.Substring(1)+"Path1Started";
            b.Append("if("+req+"){if(!"+local+"&&!"+key+"Started&&!"+key+"Accepted&&!"+key+endings[j]+"){"+
                key+"Started=true;startMissionPlace(Dialog."+path+"Path1MissionDesc1,Place."+places[j]+");"+local+"=true;}"+req+"=false;}\n");
        }
        // Keep all active handlers, reclaim only the obsolete commented blocks.
        b.Append(Regex.Replace(body,@"/\*.*?\*/","",RegexOptions.Singleline));
        int length=end+3-i;
        if(b.Length>length) throw new Exception("Quest manager size mismatch.");
        return w.Remove(i,length).Insert(i,b.ToString().PadRight(length));
    }
    static void Apply(string file,bool menu) {
        using(var r=new BinaryReader(File.Open(file,FileMode.Open,FileAccess.ReadWrite,FileShare.None))) {
            if(r.ReadUInt32()!=0x004b4150) throw new Exception("Unsupported res.pak header.");
            long limit=r.ReadUInt32();
            if(limit<20 || limit>16000000 || limit+r.ReadUInt32()!=r.BaseStream.Length) throw new Exception("Unsupported res.pak length.");
            var files=new Dictionary<string,Entry>();
            ReadNode(r,"",files,0,limit);
            if(r.BaseStream.Position!=limit-4 || Latin.GetString(r.ReadBytes(4))!="DATA") throw new Exception("Invalid PAK index.");
            Func<string,string> get = path => Read(r,files[path],path);
            string w=get(World), d=get("data.cdb");
            Require(w,"WorldwidePathManager","CrimePath1MissionDesc1","CrimePath1MissionDesc2","CrimePath1MissionDesc3","CrimePath1MissionDesc4","CrimePath1NotifLieutenant","S1CrimePath1LieutenantLeader","world.pathCrime1GuardCounter");
            Require(get("content/script/World.hx"),"pathCrime1Started","pathCrime1Accepted","pathCrime1Ended","pathCrime1GuardCounter");
            Require(get(Tiltren+"GosenbergBorderPost.l3d"),"S1GosenbergBorderPostBandit1","S1GosenbergBorderPostBandit2","PathCrimeM1","removeAccompany","goalDone","S1PrisonCriminalDaughter1");
            Require(get(Tiltren+"Prison.l3d"),"S1PrisonCriminalDaughter1","onRecruit","onAccompanyFightEvent","pathCrime1GuardCounter","S1CriminalPath1Leader");
            Require(get(Tiltren+"Region.prefab"),"S1PeraultLieutenantGroup","S1CrimePath1LieutenantLeader","S1CriminalPath1Leader","world.pathCrime1Ended","onEndFight","BorderGosenberg");
            Require(get("content/systemic/npcs.prefab"),"PatrolGuardLeader","MilitiaGuardLeader");
            Require(d,"CrimePath1NotifLieutenant","PathCrimeM1","RecipeOilProcPoison1","OilProcPoison1");
            string newWorld=PatchWorld(w), newItems=PatchItems(d);
            if(menu) {
                const string hx="content/script/World.hx";
                Require(get(Tiltren+"EdoranBorderPost.prefab"),"pathKnowledge1Started");
                Require(get("content/regions/Alazar_Aneding/Towns/T1/T1Tavern.l3d"),"pathTrade1Started");
                Require(get("content/regions/Gosenberg_1/Towns/T3/T3Tavern.prefab"),"pathMight1Started");
                newWorld=MenuWorld(w);
                Replace(r,files[hx],AddRequests(get(hx)),hx);
            }
            Replace(r,files[World],newWorld,World);
            Replace(r,files["data.cdb"],newItems,"data.cdb");
        }
    }
}
'@
}
try {
    if (-not (Test-Path -LiteralPath $base -PathType Leaf)) { throw 'Copy these files into the Wartales installation folder containing hlboot.dat.' }
    $currentHash = (Get-FileHash -LiteralPath $base -Algorithm SHA256).Hash
    if ($currentHash -notin @($questCheckboxHash,$questExistingHash,$originalHash,$checkboxHash,$existingHash,$combinedCheckboxHash,$combinedExistingHash,$test1CheckboxHash,$test1ExistingHash)) { throw 'Unsupported game build or another bytecode mod is installed. No files changed. If you have just updated Wartales, verify game files through Steam before retrying.' }
    Write-Host 'Wartales - Photomode #68 + DevMenu v0.18 (Combined Test 6)'
    Write-Host 'Options 1 and 2 enable the Ctrl+J quest menu and add ten armour layers to Ctrl+I.'
    Write-Host 'Options 3 to 5 restore the Test 3 resource backup when present. Saves are not rolled back.'
    Write-Host '1 - Install combined test (new-game checkbox)'
    Write-Host '2 - Install combined test (always enabled; single-player only)'
    Write-Host '3 - Restore original bytecode (Photomode only)'
    Write-Host '4 - Restore standalone DevMenu v0.18 (new-game checkbox)'
    Write-Host '5 - Restore standalone DevMenu v0.18 (always enabled; single-player only)'
    Write-Host 'P - Preview option 2 on temporary copies only'
    Write-Host 'Q - Quit'
    $mode = if ($CheckOnly) { 'P' } else { Read-Host 'Choose' }
    $preview = $mode -eq 'P'
    if ($preview) { $mode = '2' }
    if ($mode -eq 'Q') { return }
    if (Get-Process -Name 'Wartales' -ErrorAction SilentlyContinue) { throw 'Close Wartales before changing game bytecode.' }
    if ($mode -notin @('1','2','3','4','5')) { throw 'Unknown option. No files changed.' }
    $needBackup = -not (Test-Path -LiteralPath $backup -PathType Leaf)
    if ($needBackup -and $currentHash -ne $originalHash) { throw 'Original backup missing. No game files changed.' }
    $byteSource = if ($needBackup) { $base } else { $backup }
    [byte[]]$data = [IO.File]::ReadAllBytes($byteSource)
    if ((Hash-Bytes $data) -ne $originalHash) { throw 'Backup does not match the supported original. No game files changed.' }
    if ($mode -ne '3') {
        # Original DevMenu v0.18 changes. Validate this intermediate build before adding the menu.
        Change-Byte $data 0x469758 0x08 0x00
        Change-Byte $data 0xC2C612 0x31 0x00
        Change-Byte $data 0xC2E804 0x11 0x00
        Change-Byte $data 0xA7BD7D 0x2C 0x3A
        Change-Byte $data 0xA7BD7E 0x0E 0x80
        Change-Byte $data 0xBEB8D2 0x2C 0x3A
        Change-Byte $data 0xBEB8D3 0x05 0x80
        if ($mode -in @('2','5')) {
            Change-Byte $data 0x46976E 0x2C 0x3A
            Change-Byte $data 0x46976F 0x01 0x80
        }
        $data = Replace-Block $data 0x122A296 2063 ([Convert]::FromBase64String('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'))
        $data = Replace-Block $data 0xB54D06 62 ([Convert]::FromBase64String('wABvNMAAaA8SRJACAIIFggYNB4RCidKNyo3TA42HhhyClQMDA8AANuVHACYDAG9HAyYCAwdHAiQEwAA4phoBwAA1ggIEGQWRpQMtBToZBZDzAywFOCYFAx8tBTYmBgMLLgY0GQvAAGbDBi4LMgEOBQYNGQnAAGbLBi4JDhkFwADgFwktBQwkBMAAL+QaEcAAYG4LBC4RCQEQaAEKgKgICgoQJg8RADIPCgQmDxEDMg8KAlcMEBwFwABgcgsEDA0kB4LyJgQHEBkFgK8ELQUcGQjAAGbHBi4IGiYPCBszDw4YGQrAAOUUCDMKDhYkBMAAJi8aEcAAYG4LBC4REyYPEQAxDwoICBAKDwEKaDMQCgEAEApXDBAcBcAAYHILBAwNLQUKJg8RAAAKDyQEwABkfxoRwABgbgsELhEFJg8RADEPCgMIEAoPVwwQHAXAAGByCwQMDUMBwACGQQUr5AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQA'))
        $data = Replace-Block $data 0xB54CCA 60 ([Convert]::FromBase64String('wABvNMAAaA4QJZACAIIFggYNB4RCidKNyo3TA42HhhyClQMDRwAmAwBvRwMmAgMHRwIkBMAAOKUaAcAANYICBBkFkaUDLQUbGQWQ8wMsBRkmBQMfLQUXJgYDCy4GFQEKaAEOBSQHgvImBAcQGQWArwQtBQUZCMAAZscGLggDJg8IGzMPDgEaAcAA5VwIChkJwABmywYuCQgZBcAA4BcJLQUGGQvAAGbDBi4LBCQEwAAiK1cMCgYNHAXAAGByCwQMDUMBjVAFK9wEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQA'))
        $data = Replace-Block $data 0xA9B7E3 1823 ([Convert]::FromBase64String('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'))
        $data = Replace-Block $data 0x987258 421 ([Convert]::FromBase64String('wABk28AAU2Ifd43XjeEUAxUdCA0AwABkzBQHCRQUwABk18AAZNoDwAA2KJYjBwMDggaEQo3TjYeCtTk4DS4BHyYUAQUtFB0mFQEHARYqOBUWBAEWFzAVFhgBFggyFRYWKBcALhcUGRSRpRctFBImGBcLLhgQGRnAAGbLGC4ZDhkUwADgFxktFAwZGsAAZsMYLhoKJhsaEy4bCCYcGwQ/HRwuHQUkHpw8GhSPlh0eLRQCBhNDEwEDAFQGDRoEwAD0XwYDQAUEBgcBAwVRBQMHGQLAAFj+BRoJwABTfAABAQMAVAYJGgTAAPRfBgNABAQDCwA7DAsBAwVRBAMMGQrAAFj+BAEDAFQGCRoEwAD0XwYDQAQEAwsBOwwLAQMFUQQDDBkNwABY/gQBAwBUBgkaBMAA9F8GA0AEBAMLADsMCwEDBVEEAwwZDsAAWP4EWxAAXhAAAl4QAQleEAIKXhADDV4QBA4iD8AAU2EQGwjAAFNeAAEPRw0BAwUmEQ0ANAMRAgMLADoDJhINAU0MEgM/CwwtCxRHCgEDBSYRCgA0AxECAwsAOgMmEgoBTQwSAz8LDCwLFUcOAQMFJhEOADQDEQIDCwA6AyYSDgFNDBIDPwsMLQsLRwIBAwUmEQIANAMRAgYHOgMmBQIBTQwFA0AHDFoTAgEHQxMGE0MTAAFCGBkABAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEDAwEBAQEBAQEBAwEBAQEBAQEBAwEBAQEBAQEBAwEBAQEBAQEXAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQMBAA='))
        $data = Replace-Block $data 0x77812C 761 ([Convert]::FromBase64String('SsAANRYsgMMHgdCBzwAHjYeEQoIGDYDKgLSBp4niid4UAwMDgoIJwAA5vIKCDYKAgpeDyoKEB4J+gnyGHInhA4YWwAA3XpX3grWCSTk4B4RBlfmN0yQCgJQmAQIFRwEmAAFYJAKAlCYBAgVHAQMEAScBWAQkAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFJAibcgMEAFcJBAYKHAPAAGLUBQgJCiQNgvQmDA0SRwwmCwwAPw4LAQ8FQkcOJhEOADEPETkAEA8WDyYRDgA0EBECBhI6AyYUDgFNExQQQRITRxImCBINJBabczgIFgMmCBINJBabdDkIFhcmCBIGGRfAAECaCD8YF0cYJhUYDkcVJhoVChkZjdsaLhkOJAKAlCYHAgpHByYGBwtHBhkFwABmwwZHBSYVGA5HFSYIFQYDGwBXCRsGChwDwABi1AUICQomCBINJBabdTgIFgMmCBINJBaF8zkIFgskAoCUJgcCCkcHJh0HCEcdJhwdMyYIEgYZF8AAQJoIARAAVx4QGwPAAF/WHBceOqA9JA2C9CYfDRNHHyYLHwA/DgsBDwVCRw4mIA4AMQ8gOQARDxYPJiAOADQRIAIGIToDJiIOAU0TIhFBIRMkAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFRyEmCCEBJCObdhsDwABgUwUIIxkSha4hRxImCBINJBabeDkIFh8kAoCUJgcCCkcHJgYHC0cGGQXAAGbDBkcFJiQFEyYIIQFHJCYlJAAuJQQmJSQARyUmESQBHgMAAiURJiYkBD8nJkcnAygBOxMoGwOPlCcIEyQCgJQmBwIKRwcmBgcLRwYZBcAAZsMGRwUmCCEBGgPAAGJ1BQg6oD0kAoCUJgcCCi4HGBkEkaUHLQQWJgYHCy4GFBkrwABmywYuKxIZBMAA4BcrLQQQGQXAAGbDBi4FDiYkBRMuJAwmJSQALiUCJhEkAR4DAAIlESYmJAQ/JyYuJwUkCJw8AygBOxMoGwOPlCcIExkEwADgPiskAoCUJgcCCkcHJikHCUcpJCqbeQYTGwPAANn6KSoTJAKAlCYBAgVHAScBWABDA8AAlvwB50gRAAQEBAwEBAQEDAQEBAQEBAQEBAQEDAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQEBAQUBAQMBAQEBAQMBAQEBAQEBAQEBAQEBBwEBAQEBAwEBAQEBAQEBAQEDAwEBAQEBAQEBAQEBAQEBAQEBAQMBAQEBAQEBAQEBAwEBAQEDAQEBAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQEBAQEBBQMBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAwEBAQMAA=='))
        [Array]::Copy([BitConverter]::GetBytes([int]$data.Length), 0, $data, 4, 4)
        $baseDevHash = if ($mode -in @('2','5')) { $existingHash } else { $checkboxHash }
        if ((Hash-Bytes $data) -ne $baseDevHash) { throw 'Base DevMenu output verification failed. No game files changed.' }
    }
    if ($mode -in @('1','2')) {
        # Prepend guarded native menu branches to the verified DevMenu build.
        # Keep offsets descending. Both DevMenu variants share this layout.
        # Release the menu reference on close
        $data = Replace-Block $data 12098916 0 ([Convert]::FromBase64String('BAQEBA=='))
        $data = Replace-Block $data 12098848 23 ([Convert]::FromBase64String('wABxT8AAazAHEJCvAIIQhImCBpCvkK4kBcAAmzg5BQACBgUlwACbOAU='))
        # MenuAdmin layout and status labels
        $data = Replace-Block $data 12098308 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'))
        $data = Replace-Block $data 12096990 49 ([Convert]::FromBase64String('wABxT8AAay8cgfSQrwCBpIGkDcAAX7sNgaWAyoGnAxUIFAcJgaGDeUqCnoIGgkWQrpCvDoRCCQckF8AAmzg5FwCA0BkBwAAvbwAoAg0vAggkBMAAOoNSBSQGl8MnBQAGGwPAADbEBAAFAAIDKQ0DOglHAiQEwAA6gwYIGgfAADahBAgnAgIHUgUkBJfDJwUABBoBwAA21gIFKBRvJhkUCyYaGToqGhqZcyQEl9EBCg5UDAkaC8AA9F8MCkALCwYGAQoFUQsKBiobGsAAWpQsGwgqGxrAAWZALBsKKhsawAFmQSwbCAUYwAFmQgEKJBoGQRgKOgcFGMABZkMBCmIaBkEYCjoDBRjAAWZEAQoGGgZBGAoBCgBRCwoGGQ3AAFj+CwMOAVcIDhoJwACg3w0IBg8cA8AANsUEAgkPRwMmEAMBPxEQRxEiEsAAayUAJxGAhRIkBJfRAQoOVAwJGgvAAPRfDApACwsGBgEKBVELCgYqGxrAAWZFLBsIKhsawAFmRiwbCiobGsABZkcsGwgFGMABZkgBCi0aBkEYCjoHBRjAAWZJAQoGGgZBGAo6AwUYwAFmSgEKSRoGQRgKAQoAUQsKBhkNwABY/gsDDgFXCA4aCcAAoN8NCAYPHAPAADbFBAIJD0cDJhADAT8REEcRIhLAAGsmACcRgIUSJASX0QEKDlQMCRoLwAD0XwwKQAsLBgYBCgVRCwoGKhsawAFmSywbCCobGsABZkwsGwoqGxrAAWZNLBsIBRjAAWZOAQoiGgZBGAo6BwUYwAFmTwEKJhoGQRgKOgMFGMABZlABCiMaBkEYCgEKAFELCgYZDcAAWP4LAw4BVwgOGgnAAKDfDQgGDxwDwAA2xQQCCQ9HAyYQAwE/ERBHESISwABrKAAnEYCFEiQEl9EBCg5UDAkaC8AA9F8MCkALCwYGAQoFUQsKBiobGsABZlEsGwgqGxrAAWZSLBsKKhsawABahSwbCAUYwAFmUwEKIxoGQRgKOgcFGMABZlQBCjsaBkEYCjoDBRjAAWZVAQpLGgZBGAoBCgBRCwoGGQ3AAFj+CwMOAVcIDhoJwACg3w0IBg8cA8AANsUEAgkPRwMmEAMBPxEQRxEiEsAAaykAJxGAhRIkBJfRAQoOVAwJGgvAAPRfDApACwsGBgEKBVELCgYFGMAAP8gBChcaBkEYCgEKAFELCgYZDcAAWP4LAw4BVwgOGgnAAKDfDQgGDxwDwAA2xQQCCQ9HAyYQAwE/ERBHESISwABrLgAnEYCFEiQVl3MaAcAAL00AFUMB'))
        # Might / Marheim
        $data = Replace-Block $data 12096349 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'))
        $data = Replace-Block $data 12096195 21 ([Convert]::FromBase64String('wABxT8AAaykTTJCvAIGhgkSQvJC7kK+CBoRCCQcNDgOA0oDSgpGCPoSRJAbAAJs4OQYAJSYHAG8uByEmCgcgLAofJgoHISwKHSYKByUsChsmEQcVJhIHEi4SGDkREhcmCAcLLggVJgkIOi4JEyoJCZlzLgkRKgoJwAFmUSwKDyoKCcABZlIsCg0qCgnAAFqFLAoLBQzAAFp3AQ0tGgtBDA0DCgE7DgoGDxwQwABnJQgLDg8uEAMDCgErCcABZlkKGQHAAD0JEBkBwABrLgBDAQ=='))
        # Trade / Stromkapp
        $data = Replace-Block $data 12096182 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'))
        $data = Replace-Block $data 12096079 22 ([Convert]::FromBase64String('wABxT8AAaygUPJCvAIGhgkSWaoKNSpCvggaEQgkHDQ4DgNKA0oKRgj6EkSQHwACbODkHACUmCABvLgghJgsIICwLHyYLCCEsCx0mCwglLAsbJhIIFSYTCBIuExg5EhMXJgkICy4JFSYKCTouChMqCgqZcy4KESoLCsABZkssCw8qCwrAAWZMLAsNKgsKwAFmTSwLCwUNwABadwEOLRoMQQ0OAwsBOw8LBhAcEcAAZyUJDA8QLhEDAwsBKwrAAWZYCxkBwAA9CREZAcAAay4AQwE='))
        # Knowledge / Edoran
        $data = Replace-Block $data 12095950 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'))
        $data = Replace-Block $data 12095801 21 ([Convert]::FromBase64String('wABxT8AAayYTS5CvAIGhgkSQz5DOkK+CBoRCCQcNDgOA0oDSgpGCPoSRJAbAAJs4OQYAJSYHAG8uByEmCgcgLAofJgoHISwKHSYKByUsChsmEQcVJhIHEi4SGDkREhcmCAcLLggVJgkIOi4JEyoJCZlzLgkRKgoJwAFmRSwKDyoKCcABZkYsCg0qCgnAAWZHLAoLBQzAAFp3AQ0tGgtBDA0DCgE7DgoGDxwQwABnJQgLDg8uEAMDCgErCcABZlcKGQHAAD0JEBkBwABrLgBDAQ=='))
        # Crime / Gosenberg
        $data = Replace-Block $data 12095791 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'))
        $data = Replace-Block $data 12095748 15 ([Convert]::FromBase64String('wABxT8AAayUQL5CvAIGhkK+CBoRCCQcNDgOA0oDSgpGCPoSRJAPAAJs4OQMAJSYEAG8uBCEmBwQgLAcfJgcEISwHHSYHBCUsBxsmDgQVJg8EEi4PGDkODxcmBQQLLgUVJgYFOi4GEyoGBplzLgYRKgcGwABalCwHDyoHBsABZkAsBw0qBwbAAWZBLAcLBQnAAFp3AQotGghBCQoDBwE7CwcGDBwNwABnJQUICwwuDQMDBwErBsABZlYHGQHAAD0JDRkBwABrLgBDAQ=='))
        # Game.handleAdminKeys: Ctrl+J in single-player world mode
        $data = Replace-Block $data 4616242 0 ([Convert]::FromBase64String('BAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBA=='))
        $data = Replace-Block $data 4612568 209 ([Convert]::FromBase64String('wAA3xpGXaoPpggYAkK+QroGhBwkDkLSQs4JEhImQt8AAN+3AADhfgp6QvJC7B5DPkM6B0IHPgj6EkYEHgQcGgLQGgLQGgLSEkoNpgNIGgnwGBgYUgdcDA4LdwAA4aIEIBgYGBgYGgdOOLo4sguKF4A2BIYXhhvaEv4I/gdMDB8AAOGmGpYMTgixKj9bAADfpwAA36pDUkNKQ3ISNj9mBqoJNhEKBp8AANsyAyoRbB4T/ggaEzJDykPGB0ITZgfqGHIYchNmE2YTahNqCEIKdgp4BByIZBcAAPKIHLQUZAQeCaRkFwAA8pActBRYkAsAAmzguAgIZAcAAay4CQwEoBSAsBRAoBSEsBQ4oBSUsBQwoFxUoGBIuGAk5FxgIJAOIlCYCAwUvAgVSAiXAAJs4AgYKGgHAAGskAgpDAQ=='))
        # Menu reference, string lengths, strings and header counts
        $data = Replace-Block $data 4256929 0 ([Convert]::FromBase64String('kK8='))
        $data = Replace-Block $data 3020983 0 ([Convert]::FromBase64String('ERISGhwRFRYUHB4NERIRGRsOERsjJQcLBwc='))
        $data = Replace-Block $data 2928677 0 ([Convert]::FromBase64String('cGF0aENyaW1lMVN0YXJ0ZWQAcGF0aENyaW1lMUFjY2VwdGVkAFRoZSBCYXJvbidzIFRhbGUgSQBUaGUgQmFyb24ncyBUYWxlIEkgIFtEb25lXQBUaGUgQmFyb24ncyBUYWxlIEkgIFtBY3RpdmVdAHBhdGhLbm93bGVkZ2UxRW5kAHBhdGhLbm93bGVkZ2UxU3RhcnRlZABwYXRoS25vd2xlZGdlMUFjY2VwdGVkAFRoZSBTY2hvbGFycycgVGFsZSBJAFRoZSBTY2hvbGFycycgVGFsZSBJICBbRG9uZV0AVGhlIFNjaG9sYXJzJyBUYWxlIEkgIFtBY3RpdmVdAHBhdGhUcmFkZTFFbmQAcGF0aFRyYWRlMVN0YXJ0ZWQAcGF0aFRyYWRlMUFjY2VwdGVkAFRoZSBCcm9rZXIncyBUYWxlAFRoZSBCcm9rZXIncyBUYWxlICBbRG9uZV0AVGhlIEJyb2tlcidzIFRhbGUgIFtBY3RpdmVdAHBhdGhNaWdodDFEb25lAHBhdGhNaWdodDFTdGFydGVkAFRoZSBUYWxlIG9mIHRoZSBCcm90aGVyaG9vZABUaGUgVGFsZSBvZiB0aGUgQnJvdGhlcmhvb2QgIFtEb25lXQBUaGUgVGFsZSBvZiB0aGUgQnJvdGhlcmhvb2QgIFtBY3RpdmVdAHBtQ3JpbWUAcG1Lbm93bGVkZ2UAcG1UcmFkZQBwbU1pZ2h0AA=='))
        $data = Replace-Block $data 10772 4 ([Convert]::FromBase64String('M4gsAA=='))
        $data = Replace-Block $data 38 4 ([Convert]::FromBase64String('wACbOQ=='))
        $data = Replace-Block $data 29 4 ([Convert]::FromBase64String('wAFmWg=='))
        [Array]::Copy([BitConverter]::GetBytes([int]$data.Length), 0, $data, 4, 4)
    }
    $expectedHash = switch ($mode) { '1' {$questCheckboxHash} '2' {$questExistingHash} '3' {$originalHash} '4' {$checkboxHash} '5' {$existingHash} }
    if ((Hash-Bytes $data) -ne $expectedHash) { throw 'Output verification failed.' }
    $install = $mode -in @('1','2')
    $pak = Join-Path $PSScriptRoot 'res.pak'
    $pakBackup = $pak + '.septelle-test3.bak'
    $hasBackup = Test-Path -LiteralPath $pakBackup -PathType Leaf
    $usePak = $install -or $hasBackup
    $token = [Guid]::NewGuid().ToString('N')
    $temp = $base + '.' + $token + '.tmp'
    $rollback = $base + '.' + $token + '.rollback'
    $pakTemp = $pak + '.' + $token + '.tmp'
    $pakRoll = $pak + '.' + $token + '.rollback'
    $hlChanged = $false
    $pakChanged = $false
    try {
        [IO.File]::WriteAllBytes($temp,$data)
        if ((Get-FileHash -LiteralPath $temp).Hash -ne $expectedHash) { throw 'Temporary bytecode verification failed.' }
        $swapPak = $false
        if ($usePak) {
            if (-not (Test-Path -LiteralPath $pak -PathType Leaf)) { throw 'Missing res.pak next to hlboot.dat.' }
            Write-Host 'Checking archive, quest dependencies and armour layers...'
            $pakHash = (Get-FileHash -LiteralPath $pak).Hash
            $source = if ($hasBackup) { $pakBackup } else { $pak }
            $cleanHash = (Get-FileHash -LiteralPath $source).Hash
            [IO.File]::Copy($source,$pakTemp,$false)
            if ((Get-FileHash -LiteralPath $pakTemp).Hash -ne $cleanHash) { throw 'Temporary archive copy failed verification.' }
            [SeptellePak]::Patch($pakTemp)
            $modHash = (Get-FileHash -LiteralPath $pakTemp).Hash
            if ($cleanHash -eq '0A3C3A995F21B8409C627013E9EAA420C27669A9EE01E7D2E318B61FEBD368FD' -and $modHash -ne 'B68CAE949763C14C2EF45F51573E2E88C609367A622A1466686D6C5AF1921E02') { throw 'Archive output hash mismatch.' }
            $legacyHash = $modHash
            [IO.File]::Copy($source,$pakTemp,$true)
            if ((Get-FileHash -LiteralPath $pakTemp).Hash -ne $cleanHash) { throw 'Archive copy mismatch.' }
            [SeptellePak]::Patch4($pakTemp)
            $modHash = (Get-FileHash -LiteralPath $pakTemp).Hash
            if ($pakHash -notin @($cleanHash,$modHash,$legacyHash)) { throw 'res.pak has changed since the test was installed. Backup retained. Refusing to overwrite an update or another mod.' }
            $targetPak = if ($install) { $modHash } else { $cleanHash }
            $swapPak = $targetPak -ne $pakHash
            if ($swapPak -and -not $install) {
                [IO.File]::Copy($source,$pakTemp,$true)
                if ((Get-FileHash -LiteralPath $pakTemp).Hash -ne $cleanHash) { throw 'Restore copy failed verification.' }
            }
            if (-not $hasBackup) { $pakRoll = $pakBackup }
        }
        Write-Host "Installation directory: $PSScriptRoot"
        Write-Host "hlboot.dat SHA256 now:    $currentHash"
        Write-Host "hlboot.dat SHA256 target: $expectedHash"
        if ($needBackup -and $currentHash -ne $expectedHash) { Write-Host "Create backup: $backup" }
        if ($usePak) {
            Write-Host "res.pak SHA256 now:       $pakHash"
            Write-Host "res.pak SHA256 target:    $targetPak"
            if ($swapPak -and !$hasBackup) { Write-Host "Create backup: $pakBackup" }
        } else { Write-Host 'res.pak unchanged.' }
        Write-Host 'Setup does not replace dinput8.dll or edit saves.'
        if ($preview) { Write-Host 'Preview complete. No game files changed.'; return }
        if (!$swapPak -and $currentHash -eq $expectedHash) { Write-Host 'Already up to date. No changes.'; return }
        if ((Read-Host 'Apply the changes above? Type YES to proceed') -cne 'YES') {
            Write-Host 'Cancelled. No game files changed.'
            return
        }
        if ((Get-FileHash -LiteralPath $temp).Hash -ne $expectedHash) { throw 'Temporary bytecode changed.' }
        if ($swapPak -and (Get-FileHash -LiteralPath $pakTemp).Hash -ne $targetPak) { throw 'Temporary archive changed.' }
        if ((Get-FileHash -LiteralPath $byteSource).Hash -ne $originalHash) { throw 'Original bytecode changed.' }
        if ($usePak -and (Get-FileHash -LiteralPath $source).Hash -ne $cleanHash) { throw 'Original archive changed.' }
        if (Get-Process -Name Wartales -ErrorAction SilentlyContinue) { throw 'Close Wartales and retry.' }
        if ((Get-FileHash -LiteralPath $base).Hash -ne $currentHash) { throw 'hlboot.dat changed during installation.' }
        if ($swapPak -and (Get-FileHash -LiteralPath $pak).Hash -ne $pakHash) { throw 'res.pak changed during installation.' }
        if ($currentHash -ne $expectedHash) {
            if ($needBackup) {
                [IO.File]::Copy($base,$backup,$false)
                if ((Get-FileHash -LiteralPath $backup).Hash -ne $originalHash) { throw 'Backup verification failed.' }
            }
            [IO.File]::Replace($temp,$base,$rollback)
            $hlChanged = $true
            if ((Get-FileHash -LiteralPath $rollback).Hash -ne $currentHash) { throw 'Unexpected previous bytecode.' }
            if ((Get-FileHash -LiteralPath $base).Hash -ne $expectedHash) { throw 'Installed bytecode verification failed.' }
        }
        if ($swapPak) {
            if (Test-Path -LiteralPath $pakRoll) { throw 'Archive backup destination already exists.' }
            [IO.File]::Replace($pakTemp,$pak,$pakRoll)
            $pakChanged = $true
            if ((Get-FileHash -LiteralPath $pak).Hash -ne $targetPak -or (Get-FileHash -LiteralPath $pakRoll).Hash -ne $pakHash) { throw 'Installed archive verification failed.' }
        }
    } catch {
        $reason = $_.Exception.Message
        if ($pakChanged) {
            try { [IO.File]::Copy($pakRoll,$pak,$true) } catch { Write-Warning "Recover res.pak from $pakRoll before playing." }
        }
        if ($hlChanged) {
            try { [IO.File]::Copy($rollback,$base,$true) } catch { Write-Warning "Recover hlboot.dat from $rollback before playing." }
        }
        throw $reason
    } finally {
        foreach ($f in @($temp,$pakTemp)) { if (Test-Path -LiteralPath $f) { Remove-Item -LiteralPath $f -ErrorAction SilentlyContinue } }
    }
    if ($hlChanged) { Remove-Item -LiteralPath $rollback -ErrorAction SilentlyContinue }
    if ($pakChanged -and $hasBackup) { Remove-Item -LiteralPath $pakRoll -ErrorAction SilentlyContinue }
    if ($install) {
        Write-Host 'Test 6 installed. Ctrl+I includes ten extra armour layers. Ctrl+J selects quests on the world map. Selections are applied immediately.' -ForegroundColor Green
    } else {
        Write-Host 'Test 6 resources removed. Selected bytecode verified. Save progress and DLL are unchanged.' -ForegroundColor Green
    }
    Write-Host 'Original backups retained.'
} catch {
    Write-Host ('Installation failed: ' + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
