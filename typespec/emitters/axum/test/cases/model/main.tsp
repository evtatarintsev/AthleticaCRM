@service
namespace Demo;

model Pet {
  id: int64;
  name: string;
  tag?: string;
  nickname: string | null;
  tags: string[];
  attributes: Record<int32>;
}

model Dog extends Pet {
  breed: string;
}
