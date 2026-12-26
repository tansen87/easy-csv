import { XanCommand } from "@/types/xan";

/** Output */
export const customCommands: XanCommand[] = [
  {
    id: "output",
    name: "output",
    description: "Write output to file instead of stdout",
    descriptionCn: "将输出写入文件而非stdout",
    category: "Output",
    parameters: [
      {
        name: "path",
        type: "string",
        description: "Output file path",
        descriptionCn: "输出文件路径",
        required: true,
        isPositional: true,
      },
    ],
  },
];
