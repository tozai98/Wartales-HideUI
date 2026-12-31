using System;
using System.IO;
using System.Collections.Generic;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text;

static class Setup {
    public static void Check(bool ok,string msg){if(!ok)throw new InvalidOperationException(msg);}
    public static string Digest(byte[] data){using(var h=SHA256.Create())return BitConverter.ToString(h.ComputeHash(data)).Replace("-","");}
    public static string Hash(string path){
        if(!File.Exists(path))return "-";
        Check((File.GetAttributes(path)&FileAttributes.ReparsePoint)==0,"Verknüpfung abgelehnt: "+path);
        using(var h=SHA256.Create())using(var f=File.OpenRead(path))return BitConverter.ToString(h.ComputeHash(f)).Replace("-","");
    }
    static void Closed(){Check(Process.GetProcessesByName("Wartales").Length==0,"Bitte Wartales zuerst schließen.");}
    sealed class Entry {
        public string file,tmp,backup,prior,after;
        public bool keep,changed;
        public Entry(string path,string token,string suffix){
            file=path;tmp=file+token;prior=Hash(file);backup=file+suffix;
            keep=!File.Exists(backup);
            if(!keep)backup=file+token+".old";
        }
        public void Stage(string expected,StringBuilder log){
            after=Hash(tmp);Check(after==expected && after!="-","Prüfsumme falsch: "+tmp);
            log.AppendLine(Path.GetFileName(file)+(prior==after?"   unverändert":"   wird aktualisiert"));
            log.AppendLine("  Ist  "+prior);log.AppendLine("  Ziel "+after);
            if(prior!=after && prior!="-" && keep)log.AppendLine("  Sicherung: "+Path.GetFileName(backup));
        }
        public void Validate(){
            Check(Hash(file)==prior && Hash(tmp)==after && !File.Exists(backup),"Datei während der Prüfung geändert: "+file);
        }
        public void Apply(){
            if(after==prior)return;
            if(prior=="-")File.Move(tmp,file); else File.Replace(tmp,file,backup);
            changed=true;
            Check(Hash(file)==after && (prior=="-" || Hash(backup)==prior),"Schreibprüfung fehlgeschlagen: "+file);
        }
        public void Undo(){
            if(!changed)return;
            if(prior=="-"){Check(Hash(file)==after,"Datei unerwartet verändert");File.Delete(file);}
            else {Check(Hash(backup)==prior,"Backup prüfen");File.Copy(backup,file,true);}
            Check(Hash(file)==prior,"Wiederherstellung prüfen");
        }
    }
    public static string Run(string dir,int mode,string payload,Func<string,bool> confirm,bool level=false){
        Closed();
        Check(mode>=1 && mode<=5,"Ungültige Auswahl");
        string hl=Path.Combine(dir,"hlboot.dat"),pak=Path.Combine(dir,"res.pak"),dll=Path.Combine(dir,"dinput8.dll");
        string hb=hl+".devmenu.390d66628b94.bak",pb=pak+".septelle-test3.bak";
        string token=".wt7-"+Guid.NewGuid().ToString("N")+".tmp";
        var entries=new List<Entry>();var log=new StringBuilder();
        var original=new Dictionary<string,string>();
        log.AppendLine(dir);log.AppendLine();
        try{
            var h=new Entry(hl,token,".devmenu.390d66628b94.bak");entries.Add(h);
            Check(Array.IndexOf(GameData.Supported,h.prior)>=0,"hlboot.dat fehlt oder gehört zu einer anderen Spielversion.");
            string source=File.Exists(hb)?hb:hl;
            Check(Hash(source)==GameData.originalHash,"Originalbackup von hlboot.dat fehlt oder ist ungültig.");
            original[source]=GameData.originalHash;
            byte[] data=File.ReadAllBytes(source);
            Check(Digest(data)==GameData.originalHash,"Originaldatei geändert.");
            data=GameData.Build(data,mode);
            File.WriteAllBytes(h.tmp,data);h.Stage(Digest(data),log);
            if(mode<=2 || File.Exists(pb)){
                var p=new Entry(pak,token,".septelle-test3.bak");entries.Add(p);
                string clean=File.Exists(pb)?pb:pak;
                string baseline=Hash(clean);original[clean]=baseline;
                Check(p.prior!="-" && baseline!="-","res.pak fehlt.");
                File.Copy(clean,p.tmp);
                Check(Hash(p.tmp)==baseline,"Archivkopie fehlgeschlagen.");
                SeptellePak.LayersOnly(p.tmp);
                string layers=Hash(p.tmp);
                level=level && mode<=2;
                bool known=p.prior==baseline || p.prior==layers;
                string test=null;
                if(level || !known){
                    File.Copy(clean,p.tmp,true);
                    Check(Hash(p.tmp)==baseline,"Archivkopie verändert.");
                    SeptellePak.LevelThree(p.tmp);
                    test=Hash(p.tmp);
                    known=known || p.prior==test;
                }
                if(!known){
                    File.Copy(clean,p.tmp,true);
                    SeptellePak.Patch(p.tmp);
                    if(Hash(p.tmp)!=p.prior){
                        File.Copy(clean,p.tmp,true);
                        SeptellePak.Patch4(p.tmp);
                        Check(Hash(p.tmp)==p.prior,"Unbekanntes res.pak. Das Originalbackup bleibt erhalten.");
                    }
                    File.Copy(clean,p.tmp,true);
                    if(level)SeptellePak.LevelThree(p.tmp);
                }
                string target=level?test:layers;
                if(mode>2){File.Copy(clean,p.tmp,true);target=baseline;}
                else if(!level && Hash(p.tmp)!=layers){
                    File.Copy(clean,p.tmp,true);
                    SeptellePak.LayersOnly(p.tmp);
                }
                if(mode<=2)log.AppendLine(level?"Test 9: Vier alte Pfadquests ab jeweiliger Stufe 3.":"Test 8: Keine zusätzlichen Pfadquests.");
                p.Stage(target,log);
            }
            if(mode<=2){
                string current=Hash(dll);
                string[] compatible={GameData.Dll,"23B8AE1EC8FFAA6969A9E3DD8BE23A7CD30B1AADAE6B24D93D9794089CB1F97E","32C11386480D6F300D685FEA12E1C6FC97C98F2989F6E2330A9EE42F01C0D5AB","DC9160644715EC7A15BC1C29DBD9F17110CB28C53AA9A25B8FADF5207D219A4B","57CFCFCBDCB7B9A7DA065A3E1908C6E825AEC438F1598D05A8CEE39DCD4A42AD","4F3B6C9F1E7E7E1CE37D0AD7792D4DA323B7275D299004D5EFF9022A4DCFE65C","3E48D2C912DC3837AD078EB64AAB6AFE2F3FEBEBE7A571DB8A71255739DC46BB","70108C63E3C7B6BD0F18D1E80316BE54B588965F9C6CAC0A3EC5B214E1AD9479"};
                if(Array.IndexOf(compatible,current)>=0){log.AppendLine("dinput8.dll   kompatibel, bleibt erhalten");original[dll]=current;}
                else{
                    Check(current=="-" || current=="C63C54C908D7403115492A88AE72056F9B3C80F13D7D52B3CE1F796EA6A96B16","Unbekannte dinput8.dll im Spielordner. Die Datei bleibt unangetastet.");
                    Check(Hash(payload)==GameData.Dll,"Die mitgelieferte Photomode-DLL fehlt oder wurde verändert.");
                    var d=new Entry(dll,token,".before-test7.bak");entries.Add(d);
                    Check(d.prior==current && (current=="-"||d.keep),"Vorhandene DLL-Sicherung prüfen.");
                    File.Copy(payload,d.tmp);d.Stage(GameData.Dll,log);
                }
            }else log.AppendLine("dinput8.dll bleibt erhalten.");
            if(confirm==null)return log+"\r\nPrüfung abgeschlossen. Keine Änderungen.";
            if(!entries.Exists(x=>x.prior!=x.after))return log+"\r\nBereits eingerichtet.";
            if(!confirm(log.ToString()))return log+"\r\nAbgebrochen. Keine Änderungen.";
            foreach(var pair in original)Check(Hash(pair.Key)==pair.Value,"Quelle geändert: "+pair.Key);
            foreach(var e in entries)e.Validate();
            Closed();
            try{foreach(var e in entries)e.Apply();}
            catch(Exception ex){
                string errors="";
                for(int i=entries.Count-1;i>=0;i--)try{entries[i].Undo();}catch(Exception err){errors+="\r\nBitte prüfen: "+entries[i].file+" / "+entries[i].backup+" "+err.Message;}
                throw new Exception(ex.Message+(errors==""?" Änderungen zurückgesetzt.":errors));
            }
            foreach(var e in entries)if(e.changed&&!e.keep)Cleanup(e.backup,log);
            return log+"\r\nErfolgreich abgeschlossen. Originale Sicherungen bleiben erhalten.";
        }finally{foreach(var e in entries)Cleanup(e.tmp,log);}
    }
    static void Cleanup(string path,StringBuilder log){try{File.Delete(path);}catch(Exception){log.AppendLine("Datei verblieben: "+path);}}
}
