using System;
using System.IO;
using System.Linq;
using System.Globalization;
using System.Threading;

static class ConsoleMenu {
    static string Ask(string prompt) {
        Console.Write(prompt+" ");
        string line=Console.ReadLine();
        if(line==null)throw new OperationCanceledException("Input cancelled.");
        return line.Trim();
    }
    static bool IsGame(string path) {
        return File.Exists(Path.Combine(path,"hlboot.dat")) && File.Exists(Path.Combine(path,"res.pak"));
    }
    static string Locate(string source) {
        if(IsGame(source))return source;
        var found=DriveInfo.GetDrives().Where(d=>d.DriveType==DriveType.Fixed && d.IsReady)
            .SelectMany(d=>new[]{@"Steam",@"Program Files (x86)\Steam",@"SteamLibrary",@"Program Files\Steam"}
            .Select(lib=>Path.Combine(d.RootDirectory.FullName,lib,@"steamapps\common\Wartales")))
            .Where(IsGame).Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
        if(found.Length==1)return found[0];
        string path=Ask("Enter your Wartales folder:").Trim('"');
        if(path.Length==0 || !IsGame(path)) throw new Exception("Select the folder containing hlboot.dat and res.pak.");
        return Path.GetFullPath(path);
    }
    static int Run() {
        string source=AppDomain.CurrentDomain.BaseDirectory;
        Console.WriteLine("Wartales   |   Photomode + DevMenu\n");
        Console.WriteLine("Test 9   Legacy quests at path level 3");
        Console.WriteLine("  1   New game with developer checkbox");
        Console.WriteLine("  2   Existing single-player save\n");
        Console.WriteLine("Test 8   No legacy quests");
        Console.WriteLine("  6   New game with developer checkbox");
        Console.WriteLine("  7   Existing single-player save\n");
        Console.WriteLine("Restore");
        Console.WriteLine("  3   Original game data, keep Photomode");
        Console.WriteLine("  4   DevMenu with developer checkbox");
        Console.WriteLine("  5   DevMenu always enabled\n");
        Console.WriteLine("  P   Preview option 2       Q   Quit\n");
        string input=Ask("Select:").ToUpperInvariant();
        if(input=="Q")return 0;
        bool preview=input=="P";
        int mode;
        if(!Int32.TryParse(preview?"2":input,out mode)||mode<1||mode>7)throw new Exception("Invalid selection.");
        bool level=mode<=2;
        if(mode>=6)mode-=5;
        string folder=Locate(source);
        Console.WriteLine("Checking "+folder+" ...");
        Func<string,bool> confirm=null;
        if(!preview)confirm=delegate(string plan) {
            foreach(var line in plan.Split(new[]{'\r','\n'},StringSplitOptions.RemoveEmptyEntries))
                if(!line.StartsWith("  ") && line!=folder) Console.WriteLine(line);
            return Ask("Apply changes? [y/N]").Equals("Y",StringComparison.OrdinalIgnoreCase);
        };
        string result=Setup.Run(folder,mode,Path.Combine(source,"dinput8.dll"),confirm,level);
        Console.WriteLine(preview?result:result.TrimEnd().Split('\n').Last());
        return 0;
    }
    static int Main(){
        Thread.CurrentThread.CurrentUICulture=CultureInfo.GetCultureInfo("en-US");
        try{return Run();}
        catch(Exception ex){Console.WriteLine("Setup stopped. "+ex.Message);return 1;}
        finally{if(!Console.IsInputRedirected){Console.WriteLine("Press Enter to close.");Console.ReadLine();}}
    }
}
