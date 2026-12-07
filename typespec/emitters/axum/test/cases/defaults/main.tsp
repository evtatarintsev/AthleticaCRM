@service
namespace Demo;

enum Sort { asc, desc }

model Paging {
  limit?: int32 = 50;
  offset?: int64 = 0;
}

model Query {
  name?: string | null = null;
  note?: string = "";
  archived?: boolean = false;
  ratio?: float64 = 1;
  sort?: Sort = Sort.desc;
  tags?: string[] = #[];
  columns?: string[] = #["a", "b"];
  mapping?: Record<string> = #{};
  paging?: Paging = #{};
  plain?: string;
}
