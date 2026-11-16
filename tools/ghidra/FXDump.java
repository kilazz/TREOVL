// Ghidra script: decompile FaceFX exports and dump signatures + bodies.
// @category Analysis

import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompiledFunction;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionManager;
import ghidra.util.task.ConsoleTaskMonitor;

import java.io.PrintWriter;
import java.util.ArrayList;
import java.util.List;

public class FXDump extends GhidraScript {
    private static final String[] NAMES = {
        "FFXInitialize",
        "FFXFinalize",
        "FFXActorLoadFromFile",
        "FFXActorLoadFromMemory",
        "FFXActorCreateInstance",
        "FFXActorDestroy",
        "FFXActorMount",
        "FFXActorUnmount",
        "FFXActorGetBoneCount",
        "FFXActorGetBoneName",
        "FFXActorFindBoneIndex",
        "FFXActorGetAnimationCount",
        "FFXActorGetAnimationName",
        "FFXActorInstanceBeginFrame",
        "FFXActorInstanceEndFrame",
        "FFXActorInstanceTick",
        "FFXActorInstanceIsPlaying",
        "FFXActorInstancePlayAnimation",
        "FFXActorInstanceStopAnimation",
        "FFXActorInstanceRetrieveBoneTransform",
        "FFXActorInstanceDestroy",
        "FFXAnimationSetLoadFromFile",
        "FFXAnimationSetLoadFromMemory",
        "FFXAnimationSetGetCount",
        "FFXAnimationSetGetName",
                "FFXAnimationSetGetDuration",
        "FUN_10017df0",
        "FUN_10015380",
        "FUN_100023a0",
        "FUN_100031f0",
        "FUN_10003b00",
        "FUN_10017fe0",
        "FUN_10002930",
        "FUN_10002ac0",
        "FUN_10003dc0",
        "FUN_100038f0",
        "FUN_10009a40",
        "FUN_10002210",
        "FUN_10004070",
        "FUN_1000b500",
        "FUN_10007710",
        "FUN_10007b60",
        "FUN_10001000",
        "FUN_10003c60",
    };

    private static final String[] CALLERS_OF = {
        "FUN_10006260",
        "FUN_10008020",
        "FUN_10007f40",
        "FUN_10018060",
        "FUN_10018080",
    };

    @Override
    public void run() throws Exception {
        String outPath = System.getenv().getOrDefault("FX_DUMP_OUT", "C:/Users/Zed/AppData/Local/Temp/opencode/fx_decomp.txt");
        FunctionManager fm = currentProgram.getFunctionManager();
        DecompInterface ifc = new DecompInterface();
        ifc.openProgram(currentProgram);
        ConsoleTaskMonitor monitor = new ConsoleTaskMonitor();

        List<String> lines = new ArrayList<>();
        for (String name : NAMES) {
            Function found = null;
            for (Function f : fm.getFunctions(true)) {
                if (f.getName().equals(name)) {
                    found = f;
                    break;
                }
            }
            if (found == null) {
                lines.add("=== " + name + " : NOT FOUND ===");
                continue;
            }
            lines.add("");
            lines.add("=== " + name + " @ 0x" + found.getEntryPoint().toString() + " ===");
            try {
                ghidra.app.decompiler.DecompileResults res = ifc.decompileFunction(found, 60, monitor);
                if (res != null && res.decompileCompleted()) {
                    lines.add(res.getDecompiledFunction().getC());
                } else {
                    lines.add("DECOMPILATION FAILED");
                }
            } catch (Exception e) {
                lines.add("ERROR: " + e);
            }
        }

        // Which functions call the stream readers of the archive.
        for (String name : CALLERS_OF) {
            Function target = null;
            for (Function f : fm.getFunctions(true)) {
                if (f.getName().equals(name)) {
                    target = f;
                    break;
                }
            }
            if (target == null) {
                continue;
            }
            lines.add("");
            lines.add("=== CALLERS OF " + name + " ===");
            java.util.Set<Function> callers = target.getCallingFunctions(monitor);
            List<String> names = new ArrayList<>();
            for (Function c : callers) {
                names.add(c.getName() + "@0x" + c.getEntryPoint().toString());
            }
            java.util.Collections.sort(names);
            lines.add(String.join("\n", names));
        }

        try (PrintWriter pw = new PrintWriter(outPath, "UTF-8")) {
            pw.print(String.join("\n", lines));
        }
        println("Wrote " + outPath);
    }
}
