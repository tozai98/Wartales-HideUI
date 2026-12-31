using System;
using System.IO;

static class ConsoleMenu {
    static string Ask(string prompt) {
        Console.Write(prompt+" ");
        string line=Console.ReadLine();
        if(line==null)throw new OperationCanceledException("Eingabe abgebrochen.");
        return line.Trim();
    }
    static int Run() {
        string source=AppDomain.CurrentDomain.BaseDirectory;
        string folder=File.Exists(Path.Combine(source,"hlboot.dat"))?source:@"D:\Steam\steamapps\common\Wartales";
        Console.WriteLine("Wartales   |   Photomode + DevMenu   |   Test 9 Classic");
        Console.WriteLine("Wartales schließen und vorher eine Spielstandkopie anlegen.\n");
        Console.WriteLine("1  Kombiniert mit Entwickleroption bei Spielstart");
        Console.WriteLine("2  Kombiniert für bestehenden Einzelspieler-Spielstand");
        Console.WriteLine("3  Originale Spieldaten wiederherstellen, Photomode behalten");
        Console.WriteLine("4  DevMenu mit Entwickleroption bei Spielstart");
        Console.WriteLine("5  DevMenu dauerhaft im Einzelspieler");
        Console.WriteLine("P  Nur prüfen (Option 2)\nQ  Beenden\n");
        string input=Ask("Auswahl:").ToUpperInvariant();
        if(input=="Q")return 0;
        bool preview=input=="P";
        int mode;
        if(!Int32.TryParse(preview?"2":input,out mode)||mode<1||mode>5)throw new Exception("Ungültige Auswahl.");
        string entered=Ask("Spielordner [Enter = "+folder+"]:").Trim('"');
        if(entered.Length>0)folder=Path.GetFullPath(entered);
        if(!File.Exists(Path.Combine(folder,"hlboot.dat")))throw new Exception("hlboot.dat fehlt in "+folder);
        bool level=false;
        if(mode<=2) {
            string choice=Ask("Alte Pfadquests ab Stufe 3? J = Test 9, N = Test 8:").ToUpperInvariant();
            if(choice!="J" && choice!="N")throw new OperationCanceledException("Abbruch. Bitte J oder N eingeben.");
            level=choice=="J";
        }
        Func<string,bool> confirm=null;
        if(!preview)confirm=delegate(string plan) {
            Console.WriteLine(plan);
            return Ask("Änderungen mit JA bestätigen:").ToUpperInvariant()=="JA";
        };
        Console.WriteLine("Prüfe Dateien ...");
        Console.WriteLine(Setup.Run(folder,mode,Path.Combine(source,"dinput8.dll"),confirm,level));
        return 0;
    }
    static int Main(){
        try{return Run();}
        catch(Exception ex){Console.WriteLine("Vorgang gestoppt. "+ex.Message);return 1;}
        finally{if(!Console.IsInputRedirected){Console.WriteLine("Enter zum Schließen.");Console.ReadLine();}}
    }
}
