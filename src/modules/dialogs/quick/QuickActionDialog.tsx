import { FilterQuickForm } from "@/modules/dialogs/quick/forms/FilterQuickForm";
import { SortQuickForm } from "@/modules/dialogs/quick/forms/SortQuickForm";
import { ReplaceQuickForm } from "@/modules/dialogs/quick/forms/ReplaceQuickForm";
import { PivotQuickForm } from "@/modules/dialogs/quick/forms/PivotQuickForm";
import { DateQuickForm } from "@/modules/dialogs/quick/forms/DateQuickForm";
import { TextTransformQuickForm } from "@/modules/dialogs/quick/forms/TextTransformQuickForm";
import { NumberTransformQuickForm } from "@/modules/dialogs/quick/forms/NumberTransformQuickForm";
import { SliceQuickForm } from "@/modules/dialogs/quick/forms/SliceQuickForm";
import { PadQuickForm } from "@/modules/dialogs/quick/forms/PadQuickForm";
import { WindowQuickForm } from "@/modules/dialogs/quick/forms/WindowQuickForm";
import { BatchFilterQuickForm } from "@/modules/dialogs/quick/forms/BatchFilterQuickForm";
import { FillQuickForm } from "@/modules/dialogs/quick/forms/FillQuickForm";
import { GroupAggregateQuickForm } from "@/modules/dialogs/quick/forms/GroupAggregateQuickForm";
import { TopRowsQuickForm } from "@/modules/dialogs/quick/forms/TopRowsQuickForm";
import { RenameColumnQuickForm } from "@/modules/dialogs/quick/forms/RenameColumnQuickForm";
import { DedupQuickForm } from "@/modules/dialogs/quick/forms/DedupQuickForm";
import { SelectColumnsQuickForm } from "@/modules/dialogs/quick/forms/SelectColumnsQuickForm";
import { DropColumnsQuickForm } from "@/modules/dialogs/quick/forms/DropColumnsQuickForm";
import type { QuickFormProps } from "@/modules/dialogs/quick/types";

/** Chooses the guided form for the context menu entry the user clicked. */
export function QuickActionDialog(props: QuickFormProps) {
  switch (props.request.kind) {
    case "filter":
      return <FilterQuickForm {...props} />;
    case "sort":
      return <SortQuickForm {...props} />;
    case "replace":
      return <ReplaceQuickForm {...props} />;
    case "pivot":
      return <PivotQuickForm {...props} />;
    case "date":
      return <DateQuickForm {...props} />;
    case "text-transform":
      return <TextTransformQuickForm {...props} />;
    case "number-transform":
      return <NumberTransformQuickForm {...props} />;
    case "slice":
      return <SliceQuickForm {...props} />;
    case "pad":
      return <PadQuickForm {...props} />;
    case "window":
      return <WindowQuickForm {...props} />;
    case "batch-search":
      return <BatchFilterQuickForm {...props} />;
    case "fill":
      return <FillQuickForm {...props} />;
    case "groupby":
      return <GroupAggregateQuickForm {...props} />;
    case "top":
      return <TopRowsQuickForm {...props} />;
    case "rename-column":
      return <RenameColumnQuickForm {...props} />;
    case "dedup":
      return <DedupQuickForm {...props} />;
    case "dedup-column":
      return <DedupQuickForm {...props} />;
    case "select-columns":
      return <SelectColumnsQuickForm {...props} />;
    case "drop-columns":
      return <DropColumnsQuickForm {...props} />;
    default:
      return null;
  }
}
